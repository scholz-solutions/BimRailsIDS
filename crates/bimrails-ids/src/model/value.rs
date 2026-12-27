//! The values that a facet asks for.

use bimrails_ids_derive::Ids;

/// What a value in the model has to be: a certain text, or one of many.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Ids)]
pub enum Value {
    /// Exactly this text. The decimal separator is a point, and `true` and `false` are lower
    /// case.
    #[ids(path = "simpleValue", format = "@class: class | @name: filled")]
    Simple(String),
    /// Any value that meets the restriction.
    #[ids(path = "xs:restriction")]
    Restriction(Box<Restriction>),
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Simple(text.to_owned())
    }
}

impl From<Restriction> for Value {
    fn from(restriction: Restriction) -> Self {
        Self::Restriction(Box::new(restriction))
    }
}

/// A restriction of XML Schema. A value has to meet all kinds of limits in it, but only one
/// of the `enumerations` and one of the `patterns`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Ids)]
pub struct Restriction {
    /// An explanation of the restriction for people.
    #[ids(path = "xs:annotation/xs:documentation")]
    pub documentation: Option<String>,
    /// The kind of the values. For names, it is always `xs:string`.
    #[ids(
        path = "@base",
        values = "@class: xs:string | @name: xs:string",
        required
    )]
    pub base: Option<BaseType>,
    /// The allowed values.
    #[ids(
        path = "xs:enumeration",
        forbidden = "+base=xs:boolean",
        required = "!+patterns !+min_inclusive !+min_exclusive !+max_inclusive !+max_exclusive !+length !+min_length !+max_length !+base=xs:boolean"
    )]
    pub enumerations: Vec<Enumeration>,
    /// Regular expressions of XML Schema. They always apply to the whole value, and `^` and `$`
    /// are ordinary characters in them.
    #[ids(
        path = "xs:pattern/@value",
        format = "pattern",
        required = "+base=xs:boolean"
    )]
    pub patterns: Vec<String>,
    /// The smallest allowed value.
    #[ids(
        path = "xs:minInclusive/@value",
        forbidden = "+base=xs:string | +base=xs:anyURI | +base=xs:boolean"
    )]
    pub min_inclusive: Option<String>,
    /// All values must be greater than this one.
    #[ids(
        path = "xs:minExclusive/@value",
        forbidden = "+base=xs:string | +base=xs:anyURI | +base=xs:boolean | +min_inclusive"
    )]
    pub min_exclusive: Option<String>,
    /// The greatest allowed value.
    #[ids(
        path = "xs:maxInclusive/@value",
        forbidden = "+base=xs:string | +base=xs:anyURI | +base=xs:boolean"
    )]
    pub max_inclusive: Option<String>,
    /// All values must be smaller than this one.
    #[ids(
        path = "xs:maxExclusive/@value",
        forbidden = "+base=xs:string | +base=xs:anyURI | +base=xs:boolean | +max_inclusive"
    )]
    pub max_exclusive: Option<String>,
    /// The number of characters.
    #[ids(
        path = "xs:length/@value",
        format = "count",
        forbidden = "!+base=xs:string !+base=xs:anyURI"
    )]
    pub length: Option<String>,
    /// The smallest number of characters.
    #[ids(
        path = "xs:minLength/@value",
        format = "count",
        forbidden = "!+base=xs:string !+base=xs:anyURI | +length"
    )]
    pub min_length: Option<String>,
    /// The greatest number of characters.
    #[ids(
        path = "xs:maxLength/@value",
        format = "count",
        forbidden = "!+base=xs:string !+base=xs:anyURI | +length"
    )]
    pub max_length: Option<String>,
}

/// One allowed value of a restriction.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Ids)]
pub struct Enumeration {
    /// The value.
    #[ids(path = "@value", required)]
    pub value: Option<String>,
    /// An explanation of the value for people.
    #[ids(path = "xs:annotation/xs:documentation")]
    pub documentation: Option<String>,
}

impl From<&str> for Enumeration {
    fn from(value: &str) -> Self {
        Self {
            value: Some(value.to_owned()),
            documentation: None,
        }
    }
}

/// The kind of the values of a restriction, a data type of XML Schema.
///
/// `DataTypes.md` of the IDS documentation says which one belongs to which IFC data type,
/// e.g. `xs:double` to all numbers with decimals. It does not have the types `xs:decimal`,
/// `xs:float` and `xs:anyURI`. The IDS-Audit-tool of buildingSMART accepts the first two only
/// where no data type is known, e.g. for a material, and demands `xs:anyURI` for
/// `IFCURIREFERENCE`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Ids)]
pub enum BaseType {
    /// A text.
    #[ids(value = "xs:string")]
    String,
    /// A number, e.g. `12.5` or `1.5E3`.
    #[ids(value = "xs:double")]
    Double,
    /// An integer, e.g. `12`.
    #[ids(value = "xs:integer")]
    Integer,
    /// `true` or `false`.
    #[ids(value = "xs:boolean")]
    Boolean,
    /// A date, e.g. `2026-12-31`.
    #[ids(value = "xs:date")]
    Date,
    /// A date and time, e.g. `2026-12-31T09:30:00`.
    #[ids(value = "xs:dateTime")]
    DateTime,
    /// A time, e.g. `09:30:00`.
    #[ids(value = "xs:time")]
    Time,
    /// A duration, e.g. `P1Y6M` for a year and a half.
    #[ids(value = "xs:duration")]
    Duration,
    /// A number without an exponent, e.g. `12.5`.
    #[ids(value = "xs:decimal")]
    Decimal,
    /// A number like that of `xs:double`, but less precise.
    #[ids(value = "xs:float")]
    Float,
    /// An address.
    #[ids(value = "xs:anyURI")]
    AnyUri,
    /// A type that IDS does not have.
    #[ids(other)]
    Other(String),
}
