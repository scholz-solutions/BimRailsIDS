//! Generates the Python classes from the source of the Rust model, so that no
//! wrappers have to be written by hand.
//!
//! | Rust | Python |
//! |---|---|
//! | struct | immutable class with keyword arguments and `__replace__` |
//! | enum with content | class with a subclass for each variant |
//! | value list | `str`; the documentation of a field names the texts of its list |
//!
//! The entry of a catalogue and the notice get classes in the same way, but are no parts of
//! the model.
//!
//! The wrapper of `Facet` is called `PyFacet` in Rust and `Facet` in Python. The
//! trait `Bridge` in `src/bridge.rs` defines the Python type of each field and
//! converts the values.

use std::collections::HashMap;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::{env, fs};

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::punctuated::Punctuated;
use syn::{
    Attribute, Expr, Field, Ident, Item, ItemEnum, ItemStruct, Lit, LitStr, Meta, Token, Type,
    Visibility, parse_quote,
};

const LIBRARY: &str = "../../crates/bimrails-ids/src";

/// All enums by name. Those that are value lists have texts, each with its documentation.
type Enums = HashMap<String, Vec<(String, String)>>;

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={LIBRARY}");
    let library = Path::new(LIBRARY);
    let mut paths = Vec::new();
    for entry in fs::read_dir(library.join("model"))? {
        paths.push(entry?.path());
    }
    paths.sort();
    let model = items_of(&paths)?;
    let others = items_of(&["catalogue.rs", "notices.rs"].map(|file| library.join(file)))?;
    let enums = model.iter().chain(&others).filter_map(|item| match item {
        Item::Enum(item) => Some((item.ident.to_string(), texts(item))),
        _ => None,
    });
    let enums: Enums = enums.collect();
    let (mut code, parts) = classes(&model, &enums);
    let (other_code, others) = classes(&others, &enums);
    code.extend(other_code);
    code.extend(module(parts.iter().chain(&others)));
    code.extend(functions(&parts));
    let path = Path::new(&env::var("OUT_DIR")?).join("model.rs");
    fs::write(path, code.to_string())?;
    Ok(())
}

/// The public types in the files, and which of them can be made of a text.
fn items_of(paths: &[PathBuf]) -> Result<Vec<Item>, Box<dyn Error>> {
    let mut items = Vec::new();
    for path in paths {
        items.extend(syn::parse_file(&fs::read_to_string(path)?)?.items);
    }
    items.retain(|item| match item {
        Item::Impl(_) => made_of_text(item).is_some(),
        Item::Struct(ItemStruct { vis, .. }) | Item::Enum(ItemEnum { vis, .. }) => {
            matches!(vis, Visibility::Public(_))
        }
        _ => false,
    });
    Ok(items)
}

/// The type in an `impl From<&str> for …`.
fn made_of_text(item: &Item) -> Option<&Type> {
    let Item::Impl(item) = item else { return None };
    let (path, _) = item.trait_.as_ref()?;
    let text: syn::Path = parse_quote!(From<&str>);
    (*path == text).then_some(&*item.self_ty)
}

/// Generates the classes, and returns the names of their types.
fn classes<'a>(items: &'a [Item], enums: &Enums) -> (TokenStream, Vec<&'a Ident>) {
    let of_text: Vec<_> = items.iter().filter_map(made_of_text).collect();
    let (mut code, mut names) = (TokenStream::new(), Vec::new());
    for item in items {
        let (name, class) = match item {
            Item::Struct(item) => {
                let ident = &item.ident;
                let is_of_text = of_text.contains(&&parse_quote!(#ident));
                (ident, structure(item, enums, is_of_text))
            }
            Item::Enum(item) if is_choice(item) => (&item.ident, choice(item)),
            Item::Enum(item) => {
                code.extend(if is_open(item) {
                    value_list(item)
                } else {
                    kinds(item)
                });
                continue;
            }
            _ => continue,
        };
        code.extend(class);
        names.push(name);
    }
    (code, names)
}

/// Generates a class that wraps a struct. Where one is expected that can be made of a text,
/// the text alone is enough.
fn structure(item: &ItemStruct, enums: &Enums, is_of_text: bool) -> TokenStream {
    let (name, docs) = (&item.ident, docs(&item.attrs));
    let (class, python) = (format_ident!("Py{name}"), name.to_string());
    let getters = item.fields.iter().map(|f| getter(f, enums));
    let names: Vec<_> = item.fields.iter().filter_map(|f| f.ident.clone()).collect();
    let types: Vec<_> = item.fields.iter().map(|f| &f.ty).collect();
    let has_default = has_default(item);
    let defaults = types.iter().map(|ty| default(ty, has_default));
    let methods = methods(&names);
    let of_text = is_of_text.then(|| from_text(&class, name));
    let from_object = (!is_of_text).then(|| quote!(from_py_object,));
    quote! {
        #of_text

        #docs
        #[pyclass(frozen, eq, hash, #from_object name = #python, module = "bimrails_ids")]
        #[derive(Clone, PartialEq, Eq, Hash)]
        pub struct #class(pub #name);

        #[pymethods]
        impl #class {
            #(#getters)*

            #[new]
            #[pyo3(signature = (*, #(#names #defaults),*))]
            #[allow(clippy::too_many_arguments, reason = "keywords in Python")]
            fn new(#(#names: <#types as Bridge>::Object),*) -> Self {
                Self(#name { #(#names: Bridge::from_python(#names)),* })
            }

            /// Returns a copy with changed fields, as `copy.replace` does.
            #[pyo3(signature = (*, #(#names = Replacement::None),*))]
            #[allow(clippy::too_many_arguments, reason = "keywords in Python")]
            fn __replace__(
                &self,
                #(#names: Replacement<<#types as Bridge>::Object>),*
            ) -> Self {
                Self(#name { #(#names: #names.or(&self.0.#names)),* })
            }

            #methods
        }

        impl Bridge for #name {
            type Object = #class;

            fn to_python(self) -> #class {
                #class(self)
            }

            fn from_python(value: #class) -> Self {
                value.0
            }
        }
    }
}

/// Accepts a text in place of an object.
fn from_text(class: &Ident, name: &Ident) -> TokenStream {
    let python = name.to_string();
    quote! {
        impl FromPyObject<'_, '_> for #class {
            type Error = PyErr;
            #[cfg(feature = "stubs")]
            const INPUT_TYPE: pyo3::inspect::PyStaticExpr = {
                // The macro calls itself by this name.
                use pyo3::type_hint_union;
                type_hint_union!(
                    <Self as pyo3::PyTypeInfo>::TYPE_HINT,
                    <String as FromPyObject<'_, '_>>::INPUT_TYPE
                )
            };

            fn extract(object: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
                if let Ok(part) = object.cast::<Self>() {
                    Ok(part.get().clone())
                } else if let Ok(text) = object.extract::<String>() {
                    Ok(Self(#name::from(text.as_str())))
                } else {
                    Err(wrong_type(&object, &[#python, "str"])?)
                }
            }
        }
    }
}

/// The methods that every class with these fields has.
fn methods(fields: &[Ident]) -> TokenStream {
    quote! {
        fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
            repr(slf.as_any(), &[#(stringify!(#fields)),*])
        }

        // Nobody can change the object, so it is its own copy.
        fn __copy__(slf: Py<Self>) -> Py<Self> {
            slf
        }

        fn __deepcopy__(slf: Py<Self>, _memo: &Bound<'_, PyAny>) -> Py<Self> {
            slf
        }

        fn __getnewargs_ex__<'py>(slf: &Bound<'py, Self>) -> PyResult<((), Bound<'py, PyDict>)> {
            Ok(((), fields(slf.as_any(), &[#(stringify!(#fields)),*])?))
        }
    }
}

fn getter(field: &Field, enums: &Enums) -> TokenStream {
    let (name, ty, docs) = (&field.ident, &field.ty, docs(&field.attrs));
    let texts = allowed_texts(field, enums);
    let title = texts
        .first()
        .map(|_| quote!(#[doc = ""] #[doc = " Allowed texts:"] #[doc = ""]));
    let texts = texts
        .iter()
        .map(|(text, docs)| format!(" - `{text}`: {docs}"));
    quote! {
        #docs
        #title
        #(#[doc = #texts])*
        #[getter]
        fn #name(&self) -> <#ty as Bridge>::Object {
            self.0.#name.clone().to_python()
        }
    }
}

/// The texts of the value list of a field, as far as its annotation allows them.
fn allowed_texts(field: &Field, enums: &Enums) -> Vec<(String, String)> {
    let names = names(&field.ty);
    let mut texts = names.last().and_then(|name| enums.get(name)).cloned();
    // With a condition, they do not apply everywhere, e.g. `@name: xs:string`.
    if let Some(own) = option(&field.attrs, "values").filter(|values| !values.contains(": "))
        && let Some(texts) = &mut texts
    {
        texts.retain(|(text, _)| own.split_whitespace().any(|own| own == text));
    }
    texts.unwrap_or_default()
}

/// The names in a type, e.g. `Option` and `Value`.
fn names(ty: &Type) -> Vec<String> {
    let text = ty.to_token_stream().to_string();
    let names = text.split(|c: char| !c.is_alphanumeric());
    names
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether a struct derives `Default`. If not, it has fields that must be given.
fn has_default(item: &ItemStruct) -> bool {
    let mut derives = item.attrs.iter().filter(|a| a.path().is_ident("derive"));
    derives.any(|derive| {
        let traits = derive.parse_args_with(Punctuated::<syn::Path, Token![,]>::parse_terminated);
        traits.is_ok_and(|traits| traits.iter().any(|it| it.is_ident("Default")))
    })
}

/// The default value of a constructor parameter, if it has one.
fn default(ty: &Type, has_default: bool) -> Option<TokenStream> {
    match names(ty).first().map(String::as_str) {
        Some("Option") => Some(quote!(= None)),
        Some("Vec") => Some(quote!(= <#ty as Default>::default().to_python())),
        _ => has_default.then(|| quote!(= <#ty as Default>::default().to_python())),
    }
}

/// Converts a value list, which is a `str` in Python and has no class.
fn value_list(item: &ItemEnum) -> TokenStream {
    let name = &item.ident;
    quote! {
        impl Bridge for #name {
            type Object = String;

            fn to_python(self) -> String {
                self.as_str().to_owned()
            }

            fn from_python(value: String) -> Self {
                Self::from(value.as_str())
            }
        }
    }
}

/// Lists the kinds of a notice, whose names are a `Literal` in Python.
fn kinds(item: &ItemEnum) -> TokenStream {
    let name = &item.ident;
    let variants: Vec<_> = item.variants.iter().map(|variant| &variant.ident).collect();
    quote! {
        pub const KINDS: &[#name] = &[#(#name::#variants),*];

        #[cfg(feature = "stubs")]
        pub const KINDS_HINT: pyo3::inspect::PyStaticExpr = pyo3::type_hint_subscript!(
            pyo3::type_hint_identifier!("typing", "Literal"),
            #(pyo3::inspect::PyStaticExpr::Constant {
                value: pyo3::inspect::PyStaticConstant::Str(#name::#variants.as_str()),
            }),*
        );
    }
}

/// Generates a class for a choice, with a subclass for each variant. The content of a
/// variant is the field `value`.
///
/// Where a choice is expected, the content alone is enough, because its type tells the
/// variant: `"IFCWALL"` stands for `Value.Simple("IFCWALL")`.
fn choice(item: &ItemEnum) -> TokenStream {
    let (name, docs) = (&item.ident, docs(&item.attrs));
    let (class, python) = (format_ident!("Py{name}"), name.to_string());
    let methods = methods(&[format_ident!("value")]);
    let variants = item.variants.iter();
    let variants = variants.filter_map(|it| Some((&it.ident, &it.fields.iter().next()?.ty)));
    let (idents, types): (Vec<_>, Vec<_>) = variants.unzip();
    let contents = types.iter().filter_map(|ty| names(ty).pop());
    let contents = contents.map(|name| {
        if name == "String" {
            "str".to_owned()
        } else {
            name
        }
    });
    let variant_docs = item.variants.iter().map(|it| self::docs(&it.attrs));
    quote! {
        #docs
        #[pyclass(
            frozen, eq, hash, name = #python, module = "bimrails_ids"
        )]
        #[derive(Clone, PartialEq, Eq, Hash)]
        pub enum #class {
            #(#variant_docs #idents { value: <#types as Bridge>::Object }),*
        }

        #[pymethods]
        impl #class {
            /// What the variant contains.
            // Each variant has a getter of its own. This one tells type checkers that every
            // value has it.
            #[getter]
            fn value(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
                match self {
                    #(Self::#idents { value } => value.clone().into_py_any(py)),*
                }
            }

            #methods
        }

        impl FromPyObject<'_, '_> for #class {
            type Error = PyErr;
            #[cfg(feature = "stubs")]
            const INPUT_TYPE: pyo3::inspect::PyStaticExpr = {
                // The macro calls itself by this name.
                use pyo3::type_hint_union;
                type_hint_union!(
                    <Self as pyo3::PyTypeInfo>::TYPE_HINT,
                    #(<<#types as Bridge>::Object as FromPyObject<'_, '_>>::INPUT_TYPE),*
                )
            };

            fn extract(object: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
                if let Ok(choice) = object.cast::<Self>() {
                    Ok(choice.get().clone())
                } #(else if let Ok(value) = object.extract() {
                    Ok(Self::#idents { value })
                })* else {
                    Err(wrong_type(&object, &[#python, #(#contents),*])?)
                }
            }
        }

        impl Bridge for #name {
            type Object = #class;

            fn to_python(self) -> #class {
                match self {
                    #(Self::#idents(value) => #class::#idents { value: value.to_python() }),*
                }
            }

            fn from_python(value: #class) -> Self {
                match value {
                    #(#class::#idents { value } => Self::#idents(Bridge::from_python(value))),*
                }
            }
        }
    }
}

fn module<'a>(types: impl Iterator<Item = &'a &'a Ident>) -> TokenStream {
    let classes = types.map(|name| format_ident!("Py{name}"));
    quote! {
        #[pymodule]
        mod _core {
            #[pymodule_export]
            use super::{#(#classes),*};
            #[pymodule_export]
            use crate::functions::{edit, find_all};
        }
    }
}

/// Generates `functions`, which returns those for the class of the model that `is` accepts.
/// `kind` is for the error if there is none.
fn functions(parts: &[&Ident]) -> TokenStream {
    let classes = parts.iter().map(|name| format_ident!("Py{name}"));
    quote! {
        pub fn functions<'py>(
            kind: &Bound<'py, PyType>,
            is: impl Fn(&Bound<'py, PyType>) -> bool,
        ) -> PyResult<Functions<'py>> {
            let py = kind.py();
            let all = [#((py.get_type::<#classes>(), Functions::of::<#parts>())),*];
            let found = all.into_iter().find(|(class, _)| is(class));
            found.map(|(_, functions)| functions).ok_or_else(|| {
                PyTypeError::new_err(format!("{kind} is no class of the model, or only a variant of one"))
            })
        }
    }
}

/// Whether the variants are elements and not texts.
fn is_choice(item: &ItemEnum) -> bool {
    let mut variants = item.variants.iter();
    variants.any(|variant| option(&variant.attrs, "path").is_some())
}

/// Whether the enum is a list that a file can also have other texts for.
fn is_open(item: &ItemEnum) -> bool {
    let mut variants = item.variants.iter();
    variants.any(|variant| option(&variant.attrs, "value").is_some())
}

/// The texts of a list with their documentation. A choice has none.
fn texts(item: &ItemEnum) -> Vec<(String, String)> {
    let is_kind = !is_open(item) && !is_choice(item);
    let variants = item.variants.iter();
    let texts = variants.filter_map(|variant| {
        // The name of a kind has the words of its variant, e.g. `not allowed`.
        let kind = || is_kind.then(|| words(&variant.ident));
        let text = option(&variant.attrs, "value").or_else(kind)?;
        Some((text, doc_text(&variant.attrs)?.trim().replace('\n', "")))
    });
    texts.collect()
}

fn words(name: &Ident) -> String {
    let mut words = String::new();
    for c in name.to_string().chars() {
        if c.is_uppercase() && !words.is_empty() {
            words.push(' ');
        }
        words.extend(c.to_lowercase());
    }
    words
}

/// The text of an option in `#[ids(name = "…")]`.
fn option(attributes: &[Attribute], name: &str) -> Option<String> {
    let option = options(attributes).find(|option| option.path().is_ident(name))?;
    let value = &option.require_name_value().ok()?.value;
    Some(syn::parse2::<LitStr>(value.to_token_stream()).ok()?.value())
}

/// The options in `#[ids(…)]`.
fn options(attributes: &[Attribute]) -> impl Iterator<Item = Meta> {
    let ids = attributes.iter().filter(|a| a.path().is_ident("ids"));
    let options = ids.filter_map(|attribute| {
        let options = attribute.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated);
        options.ok()
    });
    options.flatten()
}

/// The documentation as Python has it, without links.
fn docs(attributes: &[Attribute]) -> Option<TokenStream> {
    let text = doc_text(attributes)?;
    let lines = text.split('\n');
    Some(quote!(#(#[doc = #lines])*))
}

fn doc_text(attributes: &[Attribute]) -> Option<String> {
    let docs = attributes.iter().filter(|a| a.path().is_ident("doc"));
    let lines = docs.filter_map(|a| match &a.meta.require_name_value().ok()?.value {
        Expr::Lit(text) => match &text.lit {
            Lit::Str(text) => Some(text.value()),
            _ => None,
        },
        _ => None,
    });
    let lines: Vec<_> = lines.collect();
    (!lines.is_empty()).then(|| without_links(&lines.join("\n")))
}

/// Replaces links by their texts, e.g. `[Document::notices]` by `Document.notices`.
fn without_links(text: &str) -> String {
    let mut parts = text.split('[');
    let mut result = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        match part.split_once(']') {
            Some((label, rest)) if label.starts_with('`') || rest.starts_with('(') => {
                result += &label.replace("::", ".");
                let target = rest.strip_prefix('(').and_then(|rest| rest.split_once(')'));
                result += target.map_or(rest, |(_, rest)| rest);
            }
            _ => {
                result.push('[');
                result += part;
            }
        }
    }
    result
}
