//! Reads, edits and writes IDS (Information Delivery Specification), the format of
//! buildingSMART for requirements on the information in IFC models.
//!
//! [`Document::from_xml`] reads a file and [`Document::to_xml`] writes it. The types
//! are in the module [`model`]. The library supports IDS 1.0, the only final version.
//!
//! [`Document::notices`] says what is missing or wrong. The library neither reads IFC files nor
//! checks models. It contains no lists of the classes, properties and data types of IFC, but
//! other crates can provide them: a [`Reviewer`] checks values, and in a [`Catalogue`] people
//! look something up.
//!
//! # Examples
//!
//! Requiring a fire rating for all walls:
//!
//! ```
//! use bimrails_ids::model::{Entity, Facet, IfcVersion, Info, Property, Specification};
//! use bimrails_ids::{Document, Error};
//!
//! fn main() -> Result<(), Error> {
//!     let walls = Specification {
//!         name: Some("Fire rating of walls".to_owned()),
//!         ifc_versions: vec![IfcVersion::Ifc4x3Add2],
//!         applicability: vec![Facet::Entity(Entity {
//!             name: Some("IFCWALL".into()),
//!             ..Entity::default()
//!         })],
//!         requirements: vec![Facet::Property(Property {
//!             property_set: Some("Pset_WallCommon".into()),
//!             name: Some("FireRating".into()),
//!             data_type: Some("IFCLABEL".to_owned()),
//!             ..Property::default()
//!         })],
//!         ..Specification::default()
//!     };
//!     let document = Document {
//!         info: Info {
//!             title: Some("Fire safety".to_owned()),
//!             ..Info::default()
//!         },
//!         specifications: vec![walls],
//!     };
//!     assert!(document.notices().is_empty());
//!
//!     assert_eq!(Document::from_xml(document.to_xml()?)?, document);
//!     Ok(())
//! }
//! ```

#![forbid(unsafe_code)]

// Which module does what: see `docs/architecture.md`.

mod catalogue;
mod error;
mod format;
pub mod model;
mod node;
mod notices;
mod rules;
mod xml;

pub use catalogue::{Catalogue, CatalogueEntry};
pub use error::Error;
pub use model::Document;
pub use node::{Part, edit, find_all};
pub use notices::{Notice, NoticeKind, Reviewer};
