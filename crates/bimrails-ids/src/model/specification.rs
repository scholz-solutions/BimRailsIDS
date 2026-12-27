//! A specification: which objects it is about and what they need.

use bimrails_ids_derive::Ids;

use super::Facet;

/// One requirement on an IFC model: the objects that it applies to, and the information that
/// each of them needs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Ids)]
pub struct Specification {
    /// The name.
    #[ids(path = "@name", required)]
    pub name: Option<String>,
    /// The versions of IFC that it is written for.
    #[ids(path = "@ifcVersion", list, required)]
    pub ifc_versions: Vec<IfcVersion>,
    /// Identifier for programs. No other specification of the document should have it.
    #[ids(path = "@identifier", unique)]
    pub identifier: Option<String>,
    /// Why the information is needed.
    #[ids(path = "@description")]
    pub description: Option<String>,
    /// What to do so that the model meets the specification.
    #[ids(path = "@instructions")]
    pub instructions: Option<String>,
    /// Whether the model must, may or must not contain such objects; `required` if not given.
    #[ids(path = "applicability/@minOccurs @maxOccurs")]
    pub usage: Usage,
    /// Selects the objects that the specification is about: those that match all facets.
    ///
    /// XML has a fixed order for them, from entity to material, and they are written in it.
    #[ids(path = "applicability/*", role = "applicability", sorted, required)]
    pub applicability: Vec<Facet>,
    /// What the requirements are about.
    #[ids(path = "requirements/@description")]
    pub requirements_description: Option<String>,
    /// What each selected object needs. Without any, only [`usage`](Self::usage) is checked.
    #[ids(
        path = "requirements/*",
        role = "requirements",
        forbidden = "+usage=prohibited",
        required = "+usage=optional"
    )]
    pub requirements: Vec<Facet>,
}

/// Whether a model must, may or must not contain the objects of a specification.
///
/// IDS calls it the cardinality of the specification and writes it as `minOccurs` and
/// `maxOccurs`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Ids)]
pub enum Usage {
    /// The model needs at least one such object, and all of them must meet the requirements.
    #[default]
    #[ids(value = "required", text = "1 unbounded")]
    Required,
    /// The model may have no such object. All that it has must meet the requirements.
    #[ids(value = "optional", text = "0 unbounded")]
    Optional,
    /// The model must not have such an object.
    #[ids(value = "prohibited", text = "0 0")]
    Prohibited,
    /// Other numbers, which IDS does not allow, e.g. `1 1`.
    #[ids(other)]
    Other(String),
}

/// Version of the IFC standard.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Ids)]
pub enum IfcVersion {
    /// IFC 2x3.
    #[ids(value = "IFC2X3")]
    Ifc2x3,
    /// IFC 4.
    #[ids(value = "IFC4")]
    Ifc4,
    /// IFC 4.3.
    #[ids(value = "IFC4X3_ADD2")]
    Ifc4x3Add2,
    /// A version that IDS does not have.
    #[ids(other)]
    Other(String),
}
