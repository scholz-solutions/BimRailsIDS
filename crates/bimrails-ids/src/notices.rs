//! What a person should know about a document: what is missing or wrong in it.
//!
//! The rules for the fields are annotations of the model. Only those for the values of a
//! restriction are here, because they depend on its base.

use std::any::Any;
use std::collections::HashMap;
use std::fmt;

use crate::format::{Format, is_xml_char};
use crate::model::{BaseType, Document, Restriction};
use crate::node::{Node, Path, Slot};
use crate::rules::{self, Clause, Cx, Member, Present, holds};

/// Something in a document that a person should look at.
///
/// [`Document::notices`] says with it what is missing or wrong.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Notice {
    /// The path of the field, e.g. `specifications[0].requirements[1].data_type`. Indices
    /// start at 0.
    pub path: String,
    /// What it is about.
    pub kind: NoticeKind,
    /// The notice for a person, e.g. `must be a date such as 2026-12-31`.
    pub text: String,
}

/// The kinds of a [`Notice`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NoticeKind {
    /// IDS requires the field.
    Missing,
    /// The value is not written as it has to be, e.g. a date as `31.12.2026`.
    Malformed,
    /// IDS does not allow the value here.
    NotAllowed,
    /// Another part has the same identifier. The file is valid, but programs may confuse them.
    Repeated,
}

impl NoticeKind {
    /// Returns the name of the kind, e.g. `not allowed`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Malformed => "malformed",
            Self::NotAllowed => "not allowed",
            Self::Repeated => "repeated",
        }
    }
}

impl fmt::Display for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.text)
    }
}

impl Document {
    /// Returns what is missing or wrong in the document, in its order.
    ///
    /// If there are none, or only those of the kind [`NoticeKind::Repeated`], the file from
    /// [`to_xml`](Self::to_xml) is valid by the schema of IDS. It also follows the rules that
    /// only the documentation of IDS has, as far as they can be checked without knowledge of
    /// IFC. A document with notices can still be edited and written, for example as a draft.
    ///
    /// The library does not check whether the classes, attributes, property sets and data
    /// types exist in IFC, and whether a value fits the data type of its property. The
    /// IDS-Audit-tool of buildingSMART does this for a file.
    ///
    /// # Examples
    ///
    /// ```
    /// use bimrails_ids::Document;
    ///
    /// let document = Document::default();
    /// let notices = document.notices();
    /// let notices: Vec<_> = notices.iter().map(ToString::to_string).collect();
    /// assert_eq!(notices, ["info.title: missing", "specifications: missing"]);
    /// ```
    #[must_use]
    pub fn notices(&self) -> Vec<Notice> {
        let mut search = Search::default();
        search.node(self, &Path::Document, &Cx::default());
        search.notices
    }
}

/// The notices found so far, and what is needed for them.
#[derive(Default)]
struct Search<'a> {
    notices: Vec<Notice>,
    /// The texts that should be unique, with the path of the first part that has it.
    names: HashMap<&'a str, String>,
}

impl<'a> Search<'a> {
    fn node(&mut self, node: &'a dyn Node, path: &Path<'_>, cx: &Cx<'_>) {
        let parts = node.parts();
        let present: Vec<Present<'_>> = (parts.iter())
            .filter_map(|(member, slot)| Some((member.name, slot.values().first()?.text())))
            .collect();
        let cx = &Cx {
            fields: &present,
            ..*cx
        };
        for (member, slot) in parts {
            let path = &path.of_member(member);
            let has_values = !slot.values().is_empty();
            if let Some(clause) = holds(member.required, cx).filter(|_| !has_values) {
                self.add(path, NoticeKind::Missing, missing(clause));
            } else if let Some(clause) = holds(member.forbidden, cx).filter(|_| has_values) {
                self.add(path, NoticeKind::NotAllowed, not_allowed(clause));
            } else {
                self.values(member, slot, path, cx);
            }
        }
        if let Some(restriction) = (node as &dyn Any).downcast_ref() {
            self.literals(restriction, path, cx.role);
        }
    }

    fn values(&mut self, member: &Member, slot: &'a dyn Slot, path: &Path<'_>, cx: &Cx<'_>) {
        let inner = &member.cx(cx);
        let mut counts = HashMap::new();
        for (number, value) in slot.values().into_iter().enumerate() {
            let path = &path.of_value(member, number);
            if let Some(variant) = value.variant()
                && let Some(most) = rules::value(variant.most, inner)
            {
                let count = counts.entry(variant.name).or_insert(0);
                *count += 1;
                if *count > most {
                    let text = format!("only {most} of the kind `{}` allowed", variant.name);
                    self.add(path, NoticeKind::NotAllowed, text);
                }
            }
            match value.text() {
                Some(text) => self.text(text, member, value, path, cx),
                None => self.node(value, path, inner),
            }
        }
    }

    fn text(
        &mut self,
        text: &'a str,
        member: &Member,
        value: &dyn Node,
        path: &Path<'_>,
        cx: &Cx<'_>,
    ) {
        if let Some(wrong) = text.chars().find(|c| !is_xml_char(*c)) {
            let text = format!("XML cannot contain the character {wrong:?}");
            self.add(path, NoticeKind::Malformed, text);
        }
        let options = rules::value(member.values, cx).or_else(|| value.options());
        if let Some(options) = options.filter(|options| !options.contains(&text)) {
            let text = format!("must be one of `{}`", options.join("`, `"));
            self.add(path, NoticeKind::NotAllowed, text);
        }
        if let Some(format) = rules::value(member.format, cx) {
            self.format(text, format, path);
        }
        if member.unique {
            if let Some(first) = self.names.get(text) {
                let text = format!("{text:?} is also at {first}");
                self.add(path, NoticeKind::Repeated, text);
            } else {
                self.names.insert(text, path.to_string());
            }
        }
    }

    fn format(&mut self, text: &str, format: Format, path: &Path<'_>) {
        if !format.fits(text) {
            let text = format!("must be {}", format.name());
            self.add(path, NoticeKind::Malformed, text);
        }
    }

    /// Checks that the values in a restriction are written as its base asks for, or as the
    /// place with this role does for a single text, and that its limits leave some value.
    fn literals(&mut self, restriction: &Restriction, path: &Path<'_>, role: &str) {
        let least = [
            ("min_inclusive", &restriction.min_inclusive),
            ("min_exclusive", &restriction.min_exclusive),
        ];
        let most = [
            ("max_inclusive", &restriction.max_inclusive),
            ("max_exclusive", &restriction.max_exclusive),
        ];
        if let Some(format) = format_of(restriction.base.as_ref(), role) {
            for (number, enumeration) in restriction.enumerations.iter().enumerate() {
                if let Some(text) = &enumeration.value {
                    let path = Path::Field(path, "enumerations");
                    let path = Path::Number(&path, number);
                    self.format(text, format, &Path::Field(&path, "value"));
                }
            }
            // Names have no such limits, which is a notice of its own.
            let limits = least.iter().chain(&most).filter(|_| role.is_empty());
            for (name, text) in limits {
                if let Some(text) = text {
                    self.format(text, format, &Path::Field(path, name));
                }
            }
            self.contradictions(&least, &most, format, path);
        }
        let shortest = [("min_length", &restriction.min_length)];
        let longest = [("max_length", &restriction.max_length)];
        self.contradictions(&shortest, &longest, Format::Count, path);
    }

    /// Finds an upper limit that leaves no value above the lower one.
    fn contradictions(
        &mut self,
        least: &[(&'static str, &Option<String>)],
        most: &[(&'static str, &Option<String>)],
        format: Format,
        path: &Path<'_>,
    ) {
        for (name, high) in most {
            let wrong = least.iter().find_map(|(other, low)| {
                let (low, high) = (low.as_ref()?, high.as_ref()?);
                // XML Schema allows two equal limits if both or none of them are exclusive.
                let is_same_kind = other.ends_with("_exclusive") == name.ends_with("_exclusive");
                let mut orders = format.orders(low, high).into_iter().peekable();
                let is_wrong = orders.peek().is_some()
                    && orders.all(|it| it.is_gt() || it.is_eq() && !is_same_kind);
                is_wrong.then(|| format!("leaves no value, because `{other}` is `{low}`"))
            });
            if let Some(text) = wrong {
                self.add(&Path::Field(path, name), NoticeKind::NotAllowed, text);
            }
        }
    }

    fn add(&mut self, path: &Path<'_>, kind: NoticeKind, text: impl Into<String>) {
        let (path, text) = (path.to_string(), text.into());
        self.notices.push(Notice { path, kind, text });
    }
}

/// How the values of a restriction with this base are written, if not any text is right. For
/// names, the base does not matter: if it is wrong, that is a notice of its own.
fn format_of(base: Option<&BaseType>, role: &str) -> Option<Format> {
    match base {
        _ if role == "class" => Some(Format::Class),
        _ if role == "name" => Some(Format::Filled),
        Some(BaseType::Double | BaseType::Float) => Some(Format::Double),
        Some(BaseType::Decimal) => Some(Format::Decimal),
        Some(BaseType::Integer) => Some(Format::Integer),
        Some(BaseType::Date) => Some(Format::Date),
        Some(BaseType::DateTime) => Some(Format::DateTime),
        Some(BaseType::Time) => Some(Format::Time),
        Some(BaseType::Duration) => Some(Format::Duration),
        // `xs:boolean` allows only patterns, and `xs:anyURI` almost any text.
        Some(BaseType::String | BaseType::Boolean | BaseType::AnyUri | BaseType::Other(_))
        | None => None,
    }
}

/// Why a field is required, if it is not always.
fn missing(clause: &Clause) -> String {
    let present = clause.present.iter().map(condition);
    let absent = clause.absent.iter().filter(|(_, text)| text.is_none());
    let absent: Vec<_> = absent.map(|(name, _)| *name).collect();
    let absent = (!absent.is_empty()).then(|| format!("there is no `{}`", absent.join("`, `")));
    let reasons: Vec<_> = present.chain(absent).collect();
    match &reasons[..] {
        [] => "missing".to_owned(),
        reasons => format!("missing, because {}", reasons.join(" and ")),
    }
}

/// Why a field is not allowed.
fn not_allowed(clause: &Clause) -> String {
    let role = (clause.role).map(|role| format!("it is in the `{role}`"));
    let not_role = (clause.not_role).map(|role| format!("it is directly in the `{role}`"));
    let reasons = role.into_iter().chain(clause.present.iter().map(condition));
    let exceptions = not_role
        .into_iter()
        .chain(clause.absent.iter().map(condition));
    let reasons = reasons.collect::<Vec<_>>().join(" and ");
    let exceptions = exceptions.collect::<Vec<_>>().join(" or ");
    match (reasons.as_str(), exceptions.as_str()) {
        ("", exceptions) => format!("only allowed if {exceptions}"),
        (reasons, "") => format!("not allowed, because {reasons}"),
        (reasons, exceptions) => {
            format!("not allowed, because {reasons}, unless {exceptions}")
        }
    }
}

/// What a clause says about another field.
fn condition((name, text): &(&str, Option<&str>)) -> String {
    match text {
        Some(text) => format!("`{name}` is `{text}`"),
        None => format!("there is a `{name}`"),
    }
}
