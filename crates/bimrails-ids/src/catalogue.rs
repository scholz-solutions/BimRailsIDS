//! The port for catalogues, in which people look something up while they write a document.

use std::error::Error;

use crate::model::Facet;

/// Offers facets for a document, such as classifications, materials and properties, e.g. from a
/// dictionary of the bSDD or from the standards of a company.
///
/// Other crates implement it, and editors use it, so that every editor can work with every
/// catalogue. The library itself does not call it and contains no catalogue.
///
/// Settings such as the IFC version and the language belong to the catalogue itself.
pub trait Catalogue {
    /// Returns the entries that fit a text that a person has typed, the best ones first.
    ///
    /// The catalogue decides how many it returns. An entry needs only its name and facet here,
    /// if [`details`](Self::details) adds the rest.
    ///
    /// # Errors
    ///
    /// The catalogue cannot be read, e.g. because there is no connection.
    fn search(&self, text: &str) -> Result<Vec<CatalogueEntry>, Box<dyn Error + Send + Sync>>;

    /// Returns an entry from [`search`](Self::search) with all that is known about it.
    ///
    /// # Errors
    ///
    /// The catalogue cannot be read, or no longer has the entry.
    fn details(
        &self,
        entry: &CatalogueEntry,
    ) -> Result<CatalogueEntry, Box<dyn Error + Send + Sync>>;
}

/// Something that a [`Catalogue`] contains, e.g. a class of a classification.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CatalogueEntry {
    /// The name for people, e.g. `Fire wall`. The code is in the facet.
    pub name: String,
    /// What the name means.
    pub definition: Option<String>,
    /// The facet for a document. If the entry has an address, it is the `uri` of the
    /// classification, material or property. The applicability allows no `uri`, so remove it
    /// there.
    pub facet: Facet,
    /// The IFC classes of the objects that it describes, in upper case, e.g. `IFCWALL`.
    pub ifc_classes: Vec<String>,
    /// What such objects need, e.g. the properties of a class. The facets can be used as
    /// requirements. These entries usually have no requirements of their own.
    pub requirements: Vec<CatalogueEntry>,
}
