//! Reading and writing documents as IDS XML.
//!
//! `#[derive(Ids)]` turns the annotations of each type into a table of
//! [`Binding`](binding::Binding)s, and [`read`] and [`mod@write`] interpret these tables.

pub(crate) mod binding;
pub(crate) mod read;
pub(crate) mod tree;
pub(crate) mod write;
