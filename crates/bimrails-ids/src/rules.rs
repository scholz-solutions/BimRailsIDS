//! The rules in the `ids` annotations: which fields and values are allowed or required, and
//! the conditions under which a rule applies.

use crate::Version;
use crate::format::Format;

/// What conditions are checked against: the place of a value in the document.
#[derive(Clone, Copy)]
pub(crate) struct Cx<'a> {
    pub(crate) version: Version,
    /// Role of the value, from the annotation `role`.
    pub(crate) role: &'static str,
    /// The fields of the struct that have a value. Only `notices` knows them.
    pub(crate) fields: &'a [Present<'a>],
}

/// The name of a field that has a value, and its text.
pub(crate) type Present<'a> = (&'static str, Option<&'a str>);

impl Cx<'_> {
    /// The context of a whole document.
    pub(crate) fn new(version: Version) -> Self {
        Self {
            version,
            role: "",
            fields: &[],
        }
    }
}

/// A condition. It holds if one of its clauses does.
pub(crate) type Cond = &'static [Clause];

/// Tests that must all pass. Without any, the clause always holds.
pub(crate) struct Clause {
    pub(crate) version: Option<Version>,
    pub(crate) role: Option<&'static str>,
    pub(crate) not_role: Option<&'static str>,
    /// Fields of the same struct that must have a value, or this text.
    pub(crate) present: &'static [Present<'static>],
    /// Fields of the same struct that must not have a value, or not this text.
    pub(crate) absent: &'static [Present<'static>],
}

impl Clause {
    pub(crate) fn holds(&self, cx: &Cx<'_>) -> bool {
        let is_present = |(field, text): &Present<'_>| {
            let mut own = cx.fields.iter().filter(|(name, _)| name == field);
            own.any(|(_, own)| text.is_none() || own == text)
        };
        self.version.is_none_or(|version| version == cx.version)
            && self.role.is_none_or(|role| role == cx.role)
            && self.not_role.is_none_or(|role| role != cx.role)
            && self.present.iter().all(is_present)
            && !self.absent.iter().any(is_present)
    }
}

/// The clause that makes the condition hold, if there is one.
pub(crate) fn holds(cond: Cond, cx: &Cx<'_>) -> Option<&'static Clause> {
    cond.iter().find(|clause| clause.holds(cx))
}

/// Values with conditions. The first one whose condition holds applies.
pub(crate) type Valued<T> = &'static [(Clause, T)];

/// The value that applies, if any.
pub(crate) fn value<T: Copy>(rule: Valued<T>, cx: &Cx<'_>) -> Option<T> {
    let mut rule = rule.iter();
    rule.find(|(clause, _)| clause.holds(cx)).map(|(_, v)| *v)
}

/// What the annotations say about a field, or about a variant of a choice.
pub(crate) struct Member {
    pub(crate) name: &'static str,
    /// The role of the values; empty if they have none.
    pub(crate) role: &'static str,
    pub(crate) holds: Holds,
    pub(crate) forbidden: Cond,
    pub(crate) required: Cond,
    /// The allowed texts, if they are not all of the value list.
    pub(crate) values: Valued<&'static [&'static str]>,
    /// How the text has to look.
    pub(crate) format: Valued<Format>,
    /// Whether no two values in a document should be the same.
    pub(crate) unique: bool,
    /// How many words the text has, because the file separates them by spaces; 0 for any
    /// text.
    pub(crate) words: usize,
    /// How many values of this variant a field may have; without a value, any number.
    pub(crate) most: Valued<usize>,
}

/// How many values a member holds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holds {
    /// A field that always has a value.
    Always,
    /// A field with at most one value.
    One,
    /// A field with several values.
    Many,
    /// A variant of a choice.
    Variant,
}

impl Member {
    /// The context for the values of this field or variant. Only the value of a variant
    /// keeps the role, because it belongs to the field that holds the choice.
    pub(crate) fn cx(&self, cx: &Cx<'_>) -> Cx<'static> {
        Cx {
            version: cx.version,
            role: match self.holds {
                Holds::Variant => cx.role,
                _ => self.role,
            },
            fields: &[],
        }
    }
}
