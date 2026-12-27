//! The `#[ids(...)]` annotations of fields and variants, and the table entries made from them.

use darling::util::{Flag, Override};
use darling::{FromDeriveInput, FromField, FromVariant, ast};
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::Error;
use syn::spanned::Spanned;

use crate::condition::{Cond, valued};

/// A type of the model, which has no annotations of its own.
#[derive(FromDeriveInput)]
#[darling(attributes(ids), supports(struct_named, enum_unit, enum_newtype))]
pub(crate) struct Container {
    pub(crate) ident: syn::Ident,
    pub(crate) data: ast::Data<Variant, Field>,
}

/// The annotations of a field.
#[derive(FromField)]
#[darling(attributes(ids))]
pub(crate) struct Field {
    pub(crate) ident: Option<syn::Ident>,
    pub(crate) ty: syn::Type,
    /// Elements that lead to the value, e.g. `info`, `requirements/@description` or
    /// `@name`. With `*`, the values are the children, named by their variants. The text of
    /// several attributes, e.g. `@minOccurs @maxOccurs`, is separated by spaces, and a missing
    /// one counts as `1`.
    path: Option<String>,
    /// Name for the use of the value here, e.g. `requirements`. Conditions inside the value
    /// test it with `@requirements`.
    role: Option<String>,
    /// The attribute holds several values, separated by spaces.
    list: Flag,
    /// The values are written in the order of their variants, because the schema demands it.
    sorted: Flag,
    /// Condition under which the field is not allowed.
    forbidden: Option<String>,
    /// Without this field, the file is wrong; optionally only under a condition.
    required: Option<Override<String>>,
    /// The allowed texts, separated by spaces, if they are not all of the value list. Nothing
    /// checks that the value list has them.
    values: Option<String>,
    /// How the text has to look, e.g. `date`: a variant of `crate::format::Format`.
    format: Option<String>,
    /// No two values in a document should be the same.
    unique: Flag,
}

/// The annotations of a variant.
#[derive(FromVariant)]
#[darling(attributes(ids))]
pub(crate) struct Variant {
    pub(crate) ident: syn::Ident,
    pub(crate) fields: ast::Fields<syn::Type>,
    /// Element of a variant of a choice.
    pub(crate) path: Option<String>,
    /// How many values of this variant a field may have at most, e.g. `@applicability: 1`.
    most: Option<String>,
    /// How the text has to look, as for a field.
    format: Option<String>,
    /// Text of a variant of a value list.
    pub(crate) value: Option<String>,
    /// The text in the file if it is another one, e.g. `1 unbounded`.
    pub(crate) text: Option<String>,
    /// The variant takes every text that no other variant has.
    pub(crate) other: Flag,
}

pub(crate) type Tokens = Result<TokenStream, String>;

/// Words separated by spaces.
pub(crate) fn words(text: &str) -> TokenStream {
    let words = text.split_whitespace();
    quote!(&[#(#words),*])
}

/// The location in the XML of the values of type `ty`.
fn location(path: &str, ty: &TokenStream) -> TokenStream {
    let (above, last) = path.rsplit_once('/').unwrap_or(("", path));
    let above = above.split_terminator('/');
    quote! {
        above: &[#(#above),*],
        last: #last,
        inner: <#ty as crate::xml::binding::Bindings>::BINDINGS,
        texts: <#ty as crate::xml::binding::Bindings>::TEXTS,
    }
}

fn format(text: Option<&str>, fields: &[String], span: Span) -> Tokens {
    valued(text, fields, |text| {
        let (first, rest) = text.split_at_checked(1).unwrap_or_default();
        let name = format_ident!("{}{rest}", first.to_uppercase(), span = span);
        Ok(quote!(crate::format::Format::#name))
    })
}

/// The table entries of a field or variant.
pub(crate) struct Entry {
    pub(crate) member: TokenStream,
    pub(crate) binding: TokenStream,
}

impl Field {
    /// `names` are the names of all fields.
    pub(crate) fn entry(&self, names: &[String]) -> syn::Result<Entry> {
        let span = self.ident.as_ref().map_or(self.ty.span(), Spanned::span);
        let Some(own) = &self.path else {
            return Err(Error::new(span, "expected `path`"));
        };
        let member = self.member(names, span);
        let member = member.map_err(|e| Error::new(span, e))?;
        let is_sorted = self.sorted.is_present();
        let attributes = own.split(' ').count();
        let is_text = self.list.is_present() || attributes > 1;
        let words = if is_text { attributes } else { 0 };
        let ty = &self.ty;
        let ty = quote!(<#ty as crate::xml::read::ReadField>::Value);
        let location = location(own, &ty);
        let binding = quote! {
            #location
            words: #words,
            is_sorted: #is_sorted,
        };
        Ok(Entry { member, binding })
    }

    fn member(&self, names: &[String], span: Span) -> Tokens {
        let name = self.ident.as_ref().map(ToString::to_string);
        let (ty, name) = (&self.ty, name.unwrap_or_default());
        let role = self.role.as_deref().unwrap_or_default();
        let forbidden = self.forbidden.as_deref();
        let forbidden = forbidden.map_or(Ok(Cond::default()), |t| Cond::parse(t, names))?;
        let required = match &self.required {
            Some(Override::Inherit) => Cond::always(),
            Some(Override::Explicit(text)) => Cond::parse(text, names)?,
            None => Cond::default(),
        };
        let values = valued(self.values.as_deref(), names, |t| Ok(words(t)))?;
        let format = format(self.format.as_deref(), names, span)?;
        let unique = self.unique.is_present();
        Ok(quote!(crate::rules::Member {
            name: #name,
            role: #role,
            holds: <#ty as crate::node::Field>::HOLDS,
            forbidden: #forbidden,
            required: #required,
            values: #values,
            format: #format,
            unique: #unique,
            most: &[],
        }))
    }
}

impl Variant {
    /// The type of the variant's value; none for a unit variant.
    pub(crate) fn ty(&self) -> Option<&syn::Type> {
        self.fields.fields.first()
    }

    pub(crate) fn is_boxed(&self) -> bool {
        let Some(syn::Type::Path(ty)) = self.ty() else {
            return false;
        };
        ty.path.segments.last().is_some_and(|it| it.ident == "Box")
    }

    pub(crate) fn entry(&self) -> syn::Result<Entry> {
        let error = |e: String| Error::new(self.ident.span(), e);
        let own = self.path.as_deref();
        let own = own.ok_or_else(|| error("expected `path`".to_owned()))?;
        let ty = self
            .ty()
            .ok_or_else(|| error("expected a value".to_owned()))?;
        let location = location(own, &quote!(#ty));
        let name = self.ident.to_string();
        let most = valued(self.most.as_deref(), &[], |t| {
            let most: usize = t.parse().map_err(|_| format!("`{t}` is not a number"))?;
            Ok(quote!(#most))
        });
        let most = most.map_err(error)?;
        let format = format(self.format.as_deref(), &[], self.ident.span()).map_err(error)?;
        let member = quote!(crate::rules::Member {
            name: #name,
            role: "",
            holds: crate::rules::Holds::Variant,
            forbidden: &[],
            required: &[],
            values: &[],
            format: #format,
            unique: false,
            most: #most,
        });
        let binding = quote! {
            #location
            words: 0,
            is_sorted: false,
        };
        Ok(Entry { member, binding })
    }
}
