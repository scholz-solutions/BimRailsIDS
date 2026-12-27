//! The `#[ids(...)]` annotations of types, fields and variants, and the table entries made
//! from them: a `crate::rules::Member` for the meaning and a `crate::xml::binding::Binding`
//! for the location in the XML.

use darling::util::{Flag, Override};
use darling::{FromDeriveInput, FromField, FromVariant, ast};
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::Error;
use syn::spanned::Spanned;

use crate::condition::{Cond, valued};

/// The annotations of a type.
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
    /// The field has no place in the XML that an annotation could name. Reading leaves it at
    /// its default, and it is not searched.
    pub(crate) skip: Flag,
    /// Elements that lead to the value, e.g. `info`, `requirements/@description` or
    /// `@name`. With `*`, the values are the children, named by their variants. The text of
    /// several attributes, e.g. `@minOccurs @maxOccurs`, is separated by spaces.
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
    /// The allowed texts, separated by spaces, if they are not all of the value list.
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
    /// The text in the file if it is another one, e.g. `0.9.7: IFC4X3 | IFC4X3_ADD2`.
    texts: Option<String>,
    /// The variant takes every text that no other variant has.
    pub(crate) other: Flag,
}

pub(crate) type Tokens = Result<TokenStream, String>;

/// Words separated by spaces.
pub(crate) fn words(text: &str) -> TokenStream {
    let words = text.split_whitespace();
    quote!(&[#(#words),*])
}

/// The names of a path.
fn path(text: &str) -> TokenStream {
    let names = text.split('/');
    quote!(&[#(#names),*])
}

/// The `crate::format::Format`s of an annotation.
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
    /// Makes the table entries. `names` are the names of all fields.
    pub(crate) fn entry(&self, names: &[String]) -> syn::Result<Entry> {
        let span = self.ident.as_ref().map_or(self.ty.span(), Spanned::span);
        let Some(own) = &self.path else {
            return Err(Error::new(span, "expected `path`"));
        };
        let member = self.member(names, span);
        let member = member.map_err(|e| Error::new(span, e))?;
        let path = path(own);
        let is_sorted = self.sorted.is_present();
        let ty = &self.ty;
        let value = quote!(<#ty as crate::xml::read::ReadField>::Value);
        let binding = quote! {
            path: #path,
            is_sorted: #is_sorted,
            variants: || <#value as crate::xml::binding::Bindings>::BINDINGS,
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
        let attributes = self.path.iter().flat_map(|path| path.split(' ')).count();
        let words = if self.list.is_present() || attributes > 1 {
            attributes
        } else {
            0
        };
        Ok(quote!(crate::rules::Member {
            name: #name,
            role: #role,
            holds: <#ty as crate::node::Field>::HOLDS,
            forbidden: #forbidden,
            required: #required,
            values: #values,
            format: #format,
            unique: #unique,
            words: #words,
            most: &[],
        }))
    }
}

impl Variant {
    /// The type of the variant's value; none for a unit variant.
    pub(crate) fn ty(&self) -> Option<&syn::Type> {
        self.fields.fields.first()
    }

    /// Whether the value is in a `Box`.
    pub(crate) fn is_boxed(&self) -> bool {
        let Some(syn::Type::Path(ty)) = self.ty() else {
            return false;
        };
        ty.path.segments.last().is_some_and(|it| it.ident == "Box")
    }

    /// Makes the table entries of a variant of a choice.
    pub(crate) fn entry(&self) -> syn::Result<Entry> {
        let error = |e: String| Error::new(self.ident.span(), e);
        let own = self.path.as_deref();
        let path = path(own.ok_or_else(|| error("expected `path`".to_owned()))?);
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
            words: 0,
            most: #most,
        });
        let binding = quote! {
            path: #path,
            is_sorted: false,
            variants: || &[],
        };
        Ok(Entry { member, binding })
    }

    /// The texts in the file of a variant of a value list, with their conditions.
    pub(crate) fn texts(&self) -> syn::Result<TokenStream> {
        let texts = self.texts.as_ref().or(self.value.as_ref());
        let texts = valued(texts.map(String::as_str), &[], |text| Ok(quote!(#text)));
        texts.map_err(|e| Error::new(self.ident.span(), e))
    }
}
