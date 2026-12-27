//! `#[derive(Ids)]`, which connects a type of the model with the XML of IDS through its
//! `#[ids(...)]` annotations. `docs/architecture.md` explains the tables that it generates.

mod annotations;
mod condition;

use annotations::{Container, Entry, Field, Variant};
use darling::FromDeriveInput;
use darling::ast::Data;
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, Ident, Result};

/// Implements reading, writing and editing based on the `#[ids(...)]` annotations.
#[proc_macro_derive(Ids, attributes(ids))]
pub fn derive_ids(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);
    let container = Container::from_derive_input(&input).map_err(Error::from);
    container
        .and_then(|container| expand(&container))
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn expand(container: &Container) -> Result<TokenStream> {
    let name = &container.ident;
    let implementation = match &container.data {
        Data::Struct(fields) => structure(name, &fields.fields),
        Data::Enum(variants) if variants.iter().any(|v| v.path.is_some()) => choice(name, variants),
        Data::Enum(variants) => value_list(name, variants),
    }?;
    Ok(quote! {
        #implementation

        impl crate::node::Part for #name {}
    })
}

fn tables(name: &Ident, entries: &[Entry]) -> TokenStream {
    let members = entries.iter().map(|entry| &entry.member);
    let bindings = entries.iter().map(|entry| &entry.binding);
    let index = 0..entries.len();
    quote! {
        impl #name {
            const MEMBERS: &'static [crate::rules::Member] = &[#(#members),*];
        }

        impl crate::xml::binding::Bindings for #name {
            const BINDINGS: &'static [crate::xml::binding::Binding] = &[
                #(crate::xml::binding::Binding {
                    member: &Self::MEMBERS[#index],
                    #bindings
                }),*
            ];
        }
    }
}

/// Implements reading from `element` with this body.
fn read(name: &Ident, body: &TokenStream) -> TokenStream {
    quote! {
        impl crate::xml::read::Read for #name {
            fn read(element: &crate::xml::tree::Element) -> Option<Self> {
                #body
            }
        }
    }
}

fn structure(name: &Ident, fields: &[Field]) -> Result<TokenStream> {
    let idents: Vec<_> = fields.iter().filter_map(|f| f.ident.as_ref()).collect();
    let names: Vec<String> = idents.iter().map(ToString::to_string).collect();
    let entries = fields.iter().map(|f| f.entry(&names));
    let tables = tables(name, &entries.collect::<Result<Vec<_>>>()?);
    let index: Vec<_> = (0..fields.len()).collect();
    let bindings = quote!(<Self as crate::xml::binding::Bindings>::BINDINGS);
    let xml = read(
        name,
        &quote! {
            Some(Self {
                #(#idents: crate::xml::read::ReadField::read_field(
                    &#bindings[#index], element,
                ),)*
            })
        },
    );
    Ok(quote! {
        #tables

        #xml

        impl crate::node::Node for #name {
            fn parts(&self) -> Vec<(&'static crate::rules::Member, &dyn crate::node::Slot)> {
                vec![#((&Self::MEMBERS[#index], &self.#idents)),*]
            }

            fn parts_mut(&mut self) -> Vec<&mut dyn crate::node::Slot> {
                vec![#(&mut self.#idents),*]
            }
        }
    })
}

fn choice(name: &Ident, variants: &[Variant]) -> Result<TokenStream> {
    let entries = variants.iter().map(Variant::entry);
    let tables = tables(name, &entries.collect::<Result<Vec<_>>>()?);
    let mut reads = Vec::new();
    let (mut members, mut parts, mut parts_mut) = (Vec::new(), Vec::new(), Vec::new());
    let bindings = quote!(<Self as crate::xml::binding::Bindings>::BINDINGS);
    for (i, variant) in variants.iter().enumerate() {
        let ident = &variant.ident;
        let Some(ty) = variant.ty() else {
            return Err(Error::new(ident.span(), "expected a value"));
        };
        let member = quote!(&Self::MEMBERS[#i]);
        // `Node` is about the value in the box, not the box.
        let unboxed = variant.is_boxed().then(|| quote!(*));
        members.push(quote!(Self::#ident(_) => #member));
        parts.push(quote!(Self::#ident(value) => vec![(#member, &*#unboxed value)]));
        parts_mut.push(quote!(Self::#ident(value) => vec![&mut *#unboxed value]));
        reads.push(quote!(Some(#i) => {
            <#ty as crate::xml::read::Read>::read(element).map(Self::#ident)
        }));
    }
    let xml = read(
        name,
        &quote! {
            match crate::xml::binding::variant(#bindings, element) {
                #(#reads)*
                _ => None,
            }
        },
    );
    Ok(quote! {
        #tables

        #xml

        impl crate::node::Node for #name {
            fn variant(&self) -> Option<&'static crate::rules::Member> {
                Some(match self {
                    #(#members,)*
                })
            }

            fn parts(&self) -> Vec<(&'static crate::rules::Member, &dyn crate::node::Slot)> {
                match self {
                    #(#parts,)*
                }
            }

            fn parts_mut(&mut self) -> Vec<&mut dyn crate::node::Slot> {
                match self {
                    #(#parts_mut,)*
                }
            }
        }
    })
}

fn value_list(name: &Ident, variants: &[Variant]) -> Result<TokenStream> {
    let (mut idents, mut values, mut texts) = (Vec::new(), Vec::new(), Vec::new());
    let mut other = None;
    for variant in variants {
        let ident = &variant.ident;
        match &variant.value {
            Some(value) => {
                idents.push(ident);
                values.push(value);
                texts.push(variant.text.as_ref().unwrap_or(value));
            }
            None if variant.other.is_present() => other = Some(ident),
            None => {
                return Err(Error::new(
                    ident.span(),
                    "expected `path`, `value` or `other`",
                ));
            }
        }
    }
    let Some(other) = other else {
        return Err(Error::new(name.span(), "expected a variant with `other`"));
    };
    let xml = read(
        name,
        &quote! {
            Some(match element.text.as_str() {
                #(#texts => Self::#idents,)*
                text => Self::from(text),
            })
        },
    );
    let list = idents.iter().zip(&values);
    let list = list.map(|(ident, value)| format!(" - `{ident}`: `{value}`"));
    Ok(quote! {
        impl #name {
            /// The text of the value, as in Python:
            ///
            #(#[doc = #list])*
            #[must_use]
            pub fn as_str(&self) -> &str {
                match self {
                    #(Self::#idents => #values,)*
                    Self::#other(text) => text,
                }
            }
        }

        impl std::fmt::Display for #name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.pad(self.as_str())
            }
        }

        impl From<&str> for #name {
            fn from(text: &str) -> Self {
                match text {
                    #(#values => Self::#idents,)*
                    text => Self::#other(text.to_owned()),
                }
            }
        }

        #xml

        impl crate::xml::binding::Bindings for #name {
            const TEXTS: &'static [(&'static str, &'static str)] = &[#((#values, #texts)),*];
        }

        impl crate::node::Node for #name {
            fn text(&self) -> Option<&str> {
                Some(self.as_str())
            }

            fn options(&self) -> Option<&'static [&'static str]> {
                Some(&[#(#values),*])
            }
        }
    })
}
