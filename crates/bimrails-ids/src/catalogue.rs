//! The port for sources in which people look something up while they write a document, e.g. a
//! dictionary of the bSDD or the catalogue of a company.

use std::error::Error;

use crate::model::Facet;

/// A source of facets for a document, such as classifications, materials and properties.
///
/// Other crates implement it, and editors use it, so that every editor can work with every
/// source. The library itself does not call it and contains no source.
///
/// Settings such as the IFC version and the language belong to the source itself.
pub trait Catalogue {
    /// Returns the entries that fit a text that a person has typed, the best ones first.
    ///
    /// The source decides how many it returns. They can lack everything that is not
    /// required, if [`details`](Self::details) adds it.
    ///
    /// # Errors
    ///
    /// The source cannot be read, e.g. because there is no connection.
    fn search(&self, text: &str) -> Result<Vec<CatalogueEntry>, Box<dyn Error + Send + Sync>>;

    /// Returns an entry from [`search`](Self::search) with all that the source knows about it.
    ///
    /// # Errors
    ///
    /// The source cannot be read, or no longer has the entry.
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
    /// The facet for a document. If the source has an address for the entry, it is the `uri`
    /// of the facet. The applicability allows no `uri`, so remove it there.
    pub facet: Facet,
    /// The IFC classes of the objects that it describes, in upper case, e.g. `IFCWALL`.
    pub ifc_classes: Vec<String>,
    /// What such objects need according to the source, e.g. the properties of a class. The
    /// facets can be used as requirements.
    pub requirements: Vec<CatalogueEntry>,
}
