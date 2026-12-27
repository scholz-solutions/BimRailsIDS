//! The document and the information about it.

use bimrails_ids_derive::Ids;

use super::Specification;
use crate::node::{self, Part};

/// An IDS document: a list of specifications that an IFC model can be checked against.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Ids)]
pub struct Document {
    /// Information about the document.
    #[ids(path = "info")]
    pub info: Info,
    /// The specifications. Each one is checked on its own.
    #[ids(path = "specifications/specification", required)]
    pub specifications: Vec<Specification>,
}

/// Information about a document.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Ids)]
pub struct Info {
    /// The title.
    #[ids(path = "title", required)]
    pub title: Option<String>,
    /// Who has the copyright.
    #[ids(path = "copyright")]
    pub copyright: Option<String>,
    /// Version of the document, as its author counts it.
    #[ids(path = "version")]
    pub version: Option<String>,
    /// What the document is about.
    #[ids(path = "description")]
    pub description: Option<String>,
    /// Email address of the author.
    #[ids(path = "author", format = "email")]
    pub author: Option<String>,
    /// Date of the document, e.g. `2026-12-31`.
    #[ids(path = "date", format = "date")]
    pub date: Option<String>,
    /// Why the information is required, e.g. `Quantity take-off`.
    #[ids(path = "purpose")]
    pub purpose: Option<String>,
    /// The phase or point in time at which the information is required.
    #[ids(path = "milestone")]
    pub milestone: Option<String>,
}

impl Document {
    /// Changes every value of type `T` in the document, at any depth.
    ///
    /// `T` is the type of the closure's parameter. Inner values are changed before the
    /// values that contain them.
    ///
    /// # Examples
    ///
    /// ```
    /// use bimrails_ids::Document;
    /// use bimrails_ids::model::{IfcVersion, Specification};
    ///
    /// fn also_for_ifc4(document: &mut Document) {
    ///     document.edit(|specification: &mut Specification| {
    ///         if !specification.ifc_versions.contains(&IfcVersion::Ifc4) {
    ///             specification.ifc_versions.push(IfcVersion::Ifc4);
    ///         }
    ///     });
    /// }
    /// ```
    pub fn edit<T: Part>(&mut self, change: impl FnMut(&mut T)) {
        edit(self, change);
    }

    /// Returns all values of type `T` in the document, at any depth.
    ///
    /// Inner values come before the values that contain them.
    ///
    /// # Examples
    ///
    /// ```
    /// use bimrails_ids::Document;
    /// use bimrails_ids::model::Property;
    ///
    /// fn data_types(document: &Document) -> Vec<&str> {
    ///     let properties = document.find_all::<Property>().into_iter();
    ///     properties.filter_map(|it| it.data_type.as_deref()).collect()
    /// }
    /// ```
    #[must_use]
    pub fn find_all<T: Part>(&self) -> Vec<&T> {
        find_all(self)
    }
}

/// Changes every value of type `T` in a document or a part of one, at any depth.
///
/// This includes `within` itself. For a document, it does the same as [`Document::edit`].
///
/// # Examples
///
/// Only the properties that one specification requires:
///
/// ```
/// use bimrails_ids::edit;
/// use bimrails_ids::model::{Property, Specification};
///
/// fn require_metres(specification: &mut Specification) {
///     for facet in &mut specification.requirements {
///         edit(facet, |property: &mut Property| {
///             property.data_type = Some("IFCLENGTHMEASURE".to_owned());
///         });
///     }
/// }
/// ```
pub fn edit<T: Part>(within: &mut dyn Part, mut change: impl FnMut(&mut T)) {
    node::edit(within, &mut change);
}

/// Returns all values of type `T` in a document or a part of one, at any depth.
///
/// This includes `within` itself. The order is that of [`Document::find_all`].
#[must_use]
pub fn find_all<T: Part>(within: &dyn Part) -> Vec<&T> {
    node::find(within)
}
