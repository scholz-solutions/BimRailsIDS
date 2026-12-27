//! Reads IDS XML into the model.

use super::binding::{Binding, Bindings, variant};
use super::tree::{self, Element};
use crate::Error;
use crate::model::Document;
use crate::rules::Cx;

impl Document {
    /// Reads an IDS document.
    ///
    /// `data` is the content of a file, or its text. The encoding is that of the byte order
    /// mark, UTF-8 if that fits, or else the one named in the XML declaration.
    ///
    /// Nothing is required. Elements can be in any order, and unknown ones are ignored. If an
    /// element that may occur once is repeated, the first one counts. Values that IDS does not
    /// allow are kept.
    ///
    /// Errors in the XML are accepted if the content is still clear, e.g. control characters,
    /// which are dropped, or a `&` that is not escaped. Entities that a DOCTYPE defines are
    /// not resolved: `&name;` stays as it is.
    ///
    /// # Errors
    ///
    /// If the file is truncated, is not XML, is not IDS or is nested too deeply, its encoding
    /// is unknown or wrong, or its `xsi:schemaLocation` names another version than 1.0.
    pub fn from_xml(data: impl AsRef<[u8]>) -> Result<Self, Error> {
        let root = tree::parse(data.as_ref())?;
        if root.name != "ids" {
            let reason = format!(
                "the root element is not `ids` in the namespace {}",
                tree::IDS
            );
            return Err(Error::new("XML", reason));
        }
        check_version(&root)?;
        Ok(Self::read(&root, &Cx::default()).unwrap_or_default())
    }
}

/// Refuses other versions. Only the address of the schema names it, e.g.
/// `http://standards.buildingsmart.org/IDS/1.0/ids.xsd`, because the namespace is always the
/// same.
fn check_version(root: &Element) -> Result<(), Error> {
    let mut attributes = root.children.iter();
    let location = attributes.find(|it| it.name == "@xsi:schemaLocation");
    let address = location.and_then(|it| it.text.split_once("standards.buildingsmart.org/IDS/"));
    let number = address.and_then(|(_, rest)| rest.split('/').next());
    match number.filter(|it| it.starts_with(|c: char| c.is_ascii_digit())) {
        Some(number) if number != tree::VERSION => {
            let reason = format!("`{number}` is not supported, only `{}`", tree::VERSION);
            Err(Error::new("version", reason))
        }
        _ => Ok(()),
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

/// Reads up to `most` values below `element`, to which `path` leads.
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
    found
        .flat_map(|child| read_values(binding, below, child, cx, most))
        .collect()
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
            let found = children.find(|it| it.name == name);
            found.map_or("1", |found| found.text.trim_ascii())
        });
        let text = texts.collect::<Vec<_>>().join(" ");
        return read_text(text).into_iter().collect();
    }
    if binding.member.words == 1 {
        let Some(found) = children.find(|it| it.name == name) else {
            return Vec::new();
        };
        let words = found.text.split_ascii_whitespace();
        return words
            .filter_map(|word| read_text(word.to_owned()))
            .collect();
    }
    let variants = (binding.variants)();
    let found = children.filter(|it| match name {
        "*" => variant(variants, it).is_some(),
        name => it.name == name,
    });
    let values = found.take(most).filter_map(|found| T::read(found, cx));
    values.collect()
}

impl Read for String {
    fn read(element: &Element, _: &Cx<'_>) -> Option<Self> {
        Some(element.text.clone())
    }
}

impl<T: Read> Read for Box<T> {
    fn read(element: &Element, cx: &Cx<'_>) -> Option<Self> {
        T::read(element, cx).map(Self::new)
    }
}
