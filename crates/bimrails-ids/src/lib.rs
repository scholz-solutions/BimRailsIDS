//! Reads, edits and writes IDS (Information Delivery Specification), the format of
//! buildingSMART for requirements on the information in IFC models.
//!
//! [`Document::from_xml`] reads a file and [`Document::to_xml`] writes it. The same types
//! serve the versions 0.9.7 and 1.0. They are in the module [`model`].
//!
//! [`Document::notices`] says what is missing or wrong. The library does not check IFC
//! models, and it does not know the classes, properties and data types of IFC.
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
//!         ..Document::default()
//!     };
//!     assert!(document.notices().is_empty());
//!
//!     let (again, ignored) = Document::from_xml(document.to_xml()?)?;
//!     assert_eq!(again, document);
//!     assert!(ignored.is_empty());
//!     Ok(())
//! }
//! ```

#![forbid(unsafe_code)]

// Which module does what: see `docs/architecture.md`.

mod error;
mod format;
pub mod model;
mod node;
mod notices;
mod rules;
mod xml;

pub use error::Error;
pub use model::{Document, Version, edit, find_all};
pub use node::Part;
pub use notices::{Notice, NoticeKind};
