//! Reading and writing documents as IDS XML.
//!
//! `#[derive(Ids)]` turns the annotations
//! of each type into a table of [`Binding`](binding::Binding)s, and [`read`] and
//! [`mod@write`] interpret these tables. Apart from the root element, the code itself knows
//! only two parts of a file: the attribute `base` of `xs:restriction`, whose text is a name
//! with a prefix, and the default of `minOccurs` and `maxOccurs`.
//!
//! Elements are read in any order and written in the order of the fields. In both
//! directions, a document may be incomplete, or contain more than the standard allows.

pub(crate) mod binding;
pub(crate) mod read;
pub(crate) mod tree;
pub(crate) mod write;
