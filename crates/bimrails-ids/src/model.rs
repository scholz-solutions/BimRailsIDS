//! The types of the model: one set for all versions.
//!
//! The types follow the meaning of the data, not the structure of the XML. Each meaning has
//! one type, no matter where in a document it occurs: a [`Facet`] is the same whether it
//! selects objects or requires something of them. What the standard does not allow in a place
//! is still accepted, and [`Document::notices`] finds it.
//!
//! Values are kept as they were read, even if the standard does not allow them. That is why
//! required data is `Option`, numbers and dates are `String`, and value lists have a variant
//! `Other`.

// `docs/architecture.md` explains the `ids` annotations.

mod document;
mod facet;
mod specification;
mod value;

pub use document::*;
pub use facet::*;
pub use specification::*;
pub use value::*;
