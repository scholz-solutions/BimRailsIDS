//! The syntax of the conditions in `#[ids(...)]` annotations.
//!
//! A condition is a list of clauses separated by `|` and holds if one of them does. A
//! clause is a list of tokens separated by spaces, which must all hold:
//!
//! | Token | holds |
//! |---|---|
//! | `0.9.7` | in this version |
//! | `@requirements`, `!@requirements` | in this role, not in it |
//! | `+value`, `!+value` | if this field of the same struct has a value, or has none |
//! | `+cardinality=optional`, `!+base=xs:string` | if the field has this text, or not |
//!
//! Names in conditions are those of the model, not of the XML.
//!
//! Annotations with a value can depend on conditions. They are a list of parts
//! `condition: value` separated by `|`, and the first part whose condition holds applies.
//! A part without a condition always holds.

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};

/// The versions; each is a variant of `crate::Version`.
const VERSIONS: [&str; 2] = ["0.9.7", "1.0"];

#[derive(Clone, Default)]
pub(crate) struct Clause {
    version: Option<&'static str>,
    role: Option<String>,
    not_role: Option<String>,
    present: Vec<(String, Option<String>)>,
    absent: Vec<(String, Option<String>)>,
}

/// The clauses of a condition. Without any, the condition never holds.
#[derive(Clone, Default)]
pub(crate) struct Cond(Vec<Clause>);

impl Clause {
    /// `fields` are the names of the fields that the clause can test.
    fn parse(text: &str, fields: &[String]) -> Result<Self, String> {
        // A field, or a field and its text.
        let condition = |token: &str| {
            let (name, text) = match token.split_once('=') {
                Some((name, text)) => (name, Some(text.to_owned())),
                None => (token, None),
            };
            match fields.iter().find(|own| *own == name) {
                Some(name) => Ok((name.clone(), text)),
                None => Err(format!("unknown field `{name}`")),
            }
        };
        let mut clause = Self::default();
        for token in text.split_whitespace() {
            if let Some(role) = token.strip_prefix("!@") {
                clause.not_role = Some(role.to_owned());
            } else if let Some(role) = token.strip_prefix('@') {
                clause.role = Some(role.to_owned());
            } else if let Some(field) = token.strip_prefix("!+") {
                clause.absent.push(condition(field)?);
            } else if let Some(field) = token.strip_prefix('+') {
                clause.present.push(condition(field)?);
            } else if let Some(version) = VERSIONS.iter().find(|own| **own == token) {
                clause.version = Some(version);
            } else {
                return Err(format!("unknown token `{token}`"));
            }
        }
        if text.trim().is_empty() {
            return Err("empty condition".to_owned());
        }
        Ok(clause)
    }
}

impl Cond {
    pub(crate) fn always() -> Self {
        Self(vec![Clause::default()])
    }

    pub(crate) fn parse(text: &str, fields: &[String]) -> Result<Self, String> {
        let clauses = text.split('|').map(|clause| Clause::parse(clause, fields));
        Ok(Self(clauses.collect::<Result<_, _>>()?))
    }
}

/// Generates `&[(clause, value), …]` for an annotation with conditions, which can test
/// `fields`. `value` parses a single value.
pub(crate) fn valued(
    text: Option<&str>,
    fields: &[String],
    value: impl Fn(&str) -> Result<TokenStream, String>,
) -> Result<TokenStream, String> {
    let mut parts = Vec::new();
    for part in text.iter().flat_map(|t| t.split('|')) {
        let (clause, text) = match part.split_once(": ") {
            Some((cond, text)) => (Clause::parse(cond, fields)?, text),
            None => (Clause::default(), part),
        };
        let value = value(text.trim())?;
        parts.push(quote!((#clause, #value)));
    }
    Ok(quote!(&[#(#parts),*]))
}

/// The tokens of an `Option`.
fn option(value: Option<impl ToTokens>) -> TokenStream {
    value.map_or_else(|| quote!(None), |value| quote!(Some(#value)))
}

impl ToTokens for Clause {
    fn to_tokens(&self, out: &mut TokenStream) {
        let version = option(self.version.map(|name| {
            let name = format_ident!("V{}", name.replace('.', "_"));
            quote!(crate::Version::#name)
        }));
        let (role, not_role) = (option(self.role.as_ref()), option(self.not_role.as_ref()));
        let tests = |tests: &[(String, Option<String>)]| {
            let tests = tests.iter().map(|(field, text)| {
                let text = option(text.as_ref());
                quote!((#field, #text))
            });
            quote!(&[#(#tests),*])
        };
        let (present, absent) = (tests(&self.present), tests(&self.absent));
        out.extend(quote!(crate::rules::Clause {
            version: #version,
            role: #role,
            not_role: #not_role,
            present: #present,
            absent: #absent,
        }));
    }
}

impl ToTokens for Cond {
    fn to_tokens(&self, out: &mut TokenStream) {
        let clauses = &self.0;
        out.extend(quote!(&[#(#clauses),*]));
    }
}
