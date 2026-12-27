//! Reads IDS XML into the model.

use std::collections::HashMap;

use super::binding::{Binding, Bindings, variant};
use super::tree::{self, Element};
use crate::model::{Document, Version};
use crate::rules::Cx;
use crate::{Error, Notice, NoticeKind};

impl Document {
    /// Reads an IDS document of any [`Version`].
    ///
    /// `data` is the content of a file, or its text. The encoding is that of the byte order
    /// mark, UTF-8 if that fits, or else the one named in the XML declaration.
    ///
    /// Nothing is required, and elements can be in any order. Values that IDS does not allow
    /// are kept.
    ///
    /// The version is the one in `xsi:schemaLocation`. A file that names none is read as 1.0.
    ///
    /// Errors in the XML are accepted if the content is still clear, e.g. control characters,
    /// which are dropped, or a `&` that is not escaped. Entities that a DOCTYPE defines are
    /// not resolved: `&name;` stays as it is.
    ///
    /// Returns the document and a notice of the kind [`NoticeKind::Ignored`] for all content
    /// of the file that is missing in the document, such as the elements of a vendor. There is
    /// none for comments, processing instructions, a DOCTYPE, text outside of the root element
    /// and characters that XML forbids.
    ///
    /// # Errors
    ///
    /// If the file is truncated, is not XML, is not IDS or is nested too deeply, its encoding
    /// is unknown or wrong, or it names another version, such as the draft 0.9.6.
    pub fn from_xml(data: impl AsRef<[u8]>) -> Result<(Self, Vec<Notice>), Error> {
        let root = tree::parse(data.as_ref())?;
        if root.name != "ids" {
            let reason = format!(
                "the root element is not `ids` in the namespace {}",
                tree::IDS
            );
            return Err(Error::new("XML", reason));
        }
        let version = version(&root)?;
        let document = Self::read(&root, &Cx::new(version)).unwrap_or_default();
        let mut ignored = Vec::new();
        find_ignored(&root, "ids", &mut ignored);
        Ok((
            Self {
                version,
                ..document
            },
            ignored,
        ))
    }
}

/// The version in the address of the schema, e.g. `1.0` in
/// `http://standards.buildingsmart.org/IDS/1.0/ids.xsd`. The namespace does not name it.
fn version(root: &Element) -> Result<Version, Error> {
    let mut attributes = root.children.iter();
    let Some(location) = attributes.find(|it| it.name == "@xsi:schemaLocation") else {
        return Ok(Version::default());
    };
    location.is_read.set(true);
    let address = location
        .text()
        .split_once("standards.buildingsmart.org/IDS/");
    let number = address.and_then(|(_, rest)| rest.split('/').next());
    let number = number.filter(|it| it.starts_with(|c: char| c.is_ascii_digit()));
    number.map_or(Ok(Version::default()), str::parse)
}

/// Adds a notice for each element, attribute and text in `element` that was not read. `path`
/// is its own path. The numbers of repeated elements start at 1, as in `XPath`.
fn find_ignored(element: &Element, path: &str, ignored: &mut Vec<Notice>) {
    let notice = |path: String| Notice {
        path,
        kind: NoticeKind::Ignored,
        text: "ignored, because it is unknown here, repeated or empty".to_owned(),
    };
    if element.has_unread_text() {
        ignored.push(notice(format!("{path}/text()")));
    }
    let mut counts = HashMap::new();
    for child in &element.children {
        *counts.entry(&child.name).or_insert(0) += 1;
    }
    let mut numbers = HashMap::new();
    for child in &element.children {
        let number = numbers.entry(&child.name).or_insert(0);
        *number += 1;
        let path = match counts.get(&child.name) {
            Some(2..) => format!("{path}/{}[{number}]", child.name),
            _ => format!("{path}/{}", child.name),
        };
        if child.is_read.get() {
            find_ignored(child, &path, ignored);
        } else {
            ignored.push(notice(path));
        }
    }
}

/// A type that can be read from an element or attribute.
pub(crate) trait Read: Bindings + Sized {
    /// Returns none if the element stands for no variant of a choice.
    fn read(element: &Element, cx: &Cx<'_>) -> Option<Self>;
}

/// The type of a field: one value or a container of values.
pub(crate) trait ReadField: Sized {
    type Value: Read;

    fn read_field(binding: &Binding, element: &Element, cx: &Cx<'_>) -> Self;
}

impl<T: Read + Default> ReadField for T {
    type Value = T;

    fn read_field(binding: &Binding, element: &Element, cx: &Cx<'_>) -> Self {
        read_values(binding, binding.path, element, cx, 1)
            .pop()
            .unwrap_or_default()
    }
}

impl<T: Read> ReadField for Option<T> {
    type Value = T;

    fn read_field(binding: &Binding, element: &Element, cx: &Cx<'_>) -> Self {
        read_values(binding, binding.path, element, cx, 1).pop()
    }
}

impl<T: Read> ReadField for Vec<T> {
    type Value = T;

    fn read_field(binding: &Binding, element: &Element, cx: &Cx<'_>) -> Self {
        read_values(binding, binding.path, element, cx, usize::MAX)
    }
}

/// Reads up to `most` values below `element`, to which `path` leads. Marks what they are read
/// from.
fn read_values<T: Read>(
    binding: &Binding,
    path: &[&str],
    element: &Element,
    cx: &Cx<'_>,
    most: usize,
) -> Vec<T> {
    let children = element.children.iter();
    let (name, below) = match path {
        [last] => return read_last(binding, last, element, cx, most),
        [name, below @ ..] => (name, below),
        [] => return Vec::new(),
    };
    // Of a repeated element that should exist only once, the first one counts.
    let is_repeated = binding.is_repeated() && below.len() == 1;
    let found = children
        .filter(|it| it.name == *name)
        .take(if is_repeated { most } else { 1 });
    let values = found.flat_map(|child| {
        let values = read_values(binding, below, child, cx, most);
        // An empty list says the same as none. Any other empty element is reported.
        let is_empty_list = most > 1 && !is_repeated;
        if is_empty_list || !values.is_empty() {
            child.is_read.set(true);
        }
        values
    });
    values.collect()
}

/// Reads up to `most` values, for which `name` is the last one of the path.
fn read_last<T: Read>(
    binding: &Binding,
    name: &str,
    holder: &Element,
    cx: &Cx<'_>,
    most: usize,
) -> Vec<T> {
    let cx = &binding.member.cx(cx);
    let read_text = |text| T::read(&Element::with_text("", text), cx);
    let mut children = holder.children.iter();
    if binding.member.words > 1 {
        // The attributes are `minOccurs` and `maxOccurs`, whose default in XML Schema is 1.
        let texts = name.split(' ').map(|name| {
            let mut children = holder.children.iter();
            children.find(|it| it.name == name).map_or("1", |found| {
                found.is_read.set(true);
                found.text().trim_ascii()
            })
        });
        let text = texts.collect::<Vec<_>>().join(" ");
        return read_text(text).into_iter().collect();
    }
    if binding.member.words == 1 {
        let Some(found) = children.find(|it| it.name == name) else {
            return Vec::new();
        };
        found.is_read.set(true);
        let words = found.text().split_ascii_whitespace();
        return words
            .filter_map(|word| read_text(word.to_owned()))
            .collect();
    }
    let variants = (binding.variants)();
    let found = children.filter(|it| match name {
        "*" => variant(variants, it).is_some(),
        name => it.name == name,
    });
    let values = found.take(most).filter_map(|found| {
        let value = T::read(found, cx);
        found.is_read.set(value.is_some());
        value
    });
    values.collect()
}

impl Read for String {
    fn read(element: &Element, _: &Cx<'_>) -> Option<Self> {
        Some(element.text().to_owned())
    }
}

impl<T: Read> Read for Box<T> {
    fn read(element: &Element, cx: &Cx<'_>) -> Option<Self> {
        T::read(element, cx).map(Self::new)
    }
}
