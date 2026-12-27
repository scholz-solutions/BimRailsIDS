//! The facets, which select objects of an IFC model or require something of them.

use bimrails_ids_derive::Ids;

use super::Value;

/// One aspect of an object that can be checked, e.g. its IFC class or its material.
///
/// In [`Specification::applicability`](super::Specification::applicability) it selects
/// objects, and in [`Specification::requirements`](super::Specification::requirements) it says
/// what they need.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Ids)]
pub enum Facet {
    /// The IFC class. The applicability can have only one.
    #[ids(path = "entity", most = "@applicability: 1")]
    Entity(Entity),
    /// A relation to a larger object.
    #[ids(path = "partOf")]
    PartOf(PartOf),
    /// A reference to a classification.
    #[ids(path = "classification")]
    Classification(Classification),
    /// An attribute of the IFC class.
    #[ids(path = "attribute")]
    Attribute(Attribute),
    /// A property or quantity.
    #[ids(path = "property")]
    Property(Property),
    /// A material.
    #[ids(path = "material")]
    Material(Material),
}

/// An IFC class.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Ids)]
pub struct Entity {
    /// Name of the class in upper case, e.g. `IFCWALL`. Subclasses do not count: each has to
    /// be named.
    #[ids(path = "name/*", role = "class", required)]
    pub name: Option<Value>,
    /// The predefined type, e.g. `SOLIDWALL`, or a type of the user's own.
    #[ids(path = "predefinedType/*")]
    pub predefined_type: Option<Value>,
    /// What to do so that the model meets the requirement.
    #[ids(path = "@instructions", forbidden = "!@requirements")]
    pub instructions: Option<String>,
}

/// A relation to an object that the selected one is part of, directly or through others. With
/// a [`relation`](Self::relation), all steps on the way have to be of this kind.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Ids)]
pub struct PartOf {
    /// The class of the larger object.
    #[ids(path = "entity")]
    pub entity: Entity,
    /// The kind of the relation. Without it, any kind counts.
    #[ids(path = "@relation")]
    pub relation: Option<Relation>,
    /// Whether the relation must or must not exist; required if missing.
    #[ids(
        path = "@cardinality",
        forbidden = "@applicability",
        values = "required prohibited"
    )]
    pub cardinality: Option<Cardinality>,
    /// What to do so that the model meets the requirement.
    #[ids(path = "@instructions", forbidden = "@applicability")]
    pub instructions: Option<String>,
}

/// A reference to a classification, e.g. of DIN 276 or Uniclass.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Ids)]
pub struct Classification {
    /// The code. Codes below it, e.g. `EF_25_10` for `EF_25`, count too if the model contains
    /// the hierarchy of the codes. Without a value, any code counts.
    #[ids(path = "value/*", required = "+cardinality=optional")]
    pub value: Option<Value>,
    /// Name of the classification system, as in the model.
    #[ids(path = "system/*", role = "name", required)]
    pub system: Option<Value>,
    /// Address of a definition, e.g. in the buildingSMART Data Dictionary (bSDD). It is not
    /// checked in the model.
    #[ids(path = "@uri", format = "uri", forbidden = "@applicability")]
    pub uri: Option<String>,
    /// Whether the classification must, may or must not exist; required if missing.
    #[ids(path = "@cardinality", forbidden = "@applicability")]
    pub cardinality: Option<Cardinality>,
    /// What to do so that the model meets the requirement.
    #[ids(path = "@instructions", forbidden = "@applicability")]
    pub instructions: Option<String>,
}

/// An attribute of an IFC class, e.g. its name or description.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Ids)]
pub struct Attribute {
    /// Name of the attribute, e.g. `Description`.
    #[ids(path = "name/*", role = "name", required)]
    pub name: Option<Value>,
    /// The value in SI units, e.g. metres. Without it, any value counts that is not empty.
    #[ids(path = "value/*", required = "+cardinality=optional")]
    pub value: Option<Value>,
    /// Whether the attribute must, may or must not have the value; required if missing.
    #[ids(path = "@cardinality", forbidden = "@applicability")]
    pub cardinality: Option<Cardinality>,
    /// What to do so that the model meets the requirement.
    #[ids(path = "@instructions", forbidden = "@applicability")]
    pub instructions: Option<String>,
}

/// A property of a property set, or a quantity of a quantity set.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Ids)]
pub struct Property {
    /// Name of the property set, e.g. `Pset_WallCommon`.
    #[ids(path = "propertySet/*", role = "name", required)]
    pub property_set: Option<Value>,
    /// Name of the property, e.g. `FireRating`. IDS calls it `baseName`.
    #[ids(path = "baseName/*", role = "name", required)]
    pub name: Option<Value>,
    /// The value in SI units, e.g. metres. Without it, any value counts that is not empty.
    #[ids(path = "value/*", forbidden = "+cardinality=prohibited")]
    pub value: Option<Value>,
    /// The IFC data type in upper case, e.g. `IFCLABEL`.
    #[ids(
        path = "@dataType",
        format = "upper",
        forbidden = "+cardinality=prohibited",
        required = "+value !+cardinality=prohibited | +cardinality=optional"
    )]
    pub data_type: Option<String>,
    /// Address of a definition, e.g. in the buildingSMART Data Dictionary (bSDD). It is not
    /// checked in the model.
    #[ids(path = "@uri", format = "uri", forbidden = "@applicability")]
    pub uri: Option<String>,
    /// Whether the property must, may or must not exist; required if missing.
    #[ids(path = "@cardinality", forbidden = "@applicability")]
    pub cardinality: Option<Cardinality>,
    /// What to do so that the model meets the requirement.
    #[ids(path = "@instructions", forbidden = "@applicability")]
    pub instructions: Option<String>,
}

/// A material.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Ids)]
pub struct Material {
    /// Name or category of the material. Without it, any material counts.
    #[ids(path = "value/*", required = "+cardinality=optional")]
    pub value: Option<Value>,
    /// Address of a definition, e.g. in the buildingSMART Data Dictionary (bSDD). It is not
    /// checked in the model.
    #[ids(path = "@uri", format = "uri", forbidden = "@applicability")]
    pub uri: Option<String>,
    /// Whether the material must, may or must not exist; required if missing.
    #[ids(path = "@cardinality", forbidden = "@applicability")]
    pub cardinality: Option<Cardinality>,
    /// What to do so that the model meets the requirement.
    #[ids(path = "@instructions", forbidden = "@applicability")]
    pub instructions: Option<String>,
}

/// Whether an object must, may or must not have what a facet describes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Ids)]
pub enum Cardinality {
    /// It must have it, with the right value.
    #[ids(value = "required")]
    Required,
    /// It may lack it. If it has it, the value and the data type must be right.
    #[ids(value = "optional")]
    Optional,
    /// It must not have it. If the facet has a value, only this value is not allowed. A
    /// property cannot have a value then.
    #[ids(value = "prohibited")]
    Prohibited,
    /// A value that IDS does not have.
    #[ids(other)]
    Other(String),
}

/// The kind of a relation between a part and a larger object, named after its IFC class.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Ids)]
pub enum Relation {
    /// The object is a part of another one, e.g. a flight of a stair.
    #[ids(value = "IFCRELAGGREGATES")]
    Aggregates,
    /// The object is in a group, e.g. a system.
    #[ids(value = "IFCRELASSIGNSTOGROUP")]
    AssignsToGroup,
    /// The object is in a spatial structure, e.g. a storey.
    #[ids(value = "IFCRELCONTAINEDINSPATIALSTRUCTURE")]
    ContainedInSpatialStructure,
    /// The object is attached to another one, e.g. a tap to a basin.
    #[ids(value = "IFCRELNESTS")]
    Nests,
    /// The object fills an opening in another one, e.g. a door in a wall.
    #[ids(value = "IFCRELVOIDSELEMENT IFCRELFILLSELEMENT")]
    VoidsAndFills,
    /// A relation that IDS does not have.
    #[ids(other)]
    Other(String),
}
