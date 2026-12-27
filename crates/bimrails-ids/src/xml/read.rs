use super::binding::{Binding, Bindings, variant};
use super::tree::{self, Element};
use crate::Error;
use crate::model::Document;

impl Document {
    /// Reads an IDS document.
    ///
    /// `data` is the content of a file, or its text. The encoding is UTF-16 if the first bytes
    /// say so, UTF-8 if that fits, or else the one named in the XML declaration.
    ///
    /// Every field can be missing, and elements can be in any order. Unknown elements, unknown
    /// attributes and comments are ignored, and missing when the document is written again. If the
    /// model has room for only one of several elements, the first one counts. Values that IDS does
    /// not allow are kept.
    ///
    /// Errors in the XML are not repaired. The parser tolerates a few, e.g. a lone `&` in a text.
    /// Entities that a DOCTYPE defines are not supported.
    ///
    /// # Errors
    ///
    /// If the file is truncated, is not correct XML, is not IDS or is nested too deeply, its encoding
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
        Ok(Self::read(&root).unwrap_or_default())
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
    // The addresses of the first drafts end with, for example, `IDS/ids_09.xsd`.
    let number = number.map(|it| it.trim_start_matches("ids_").trim_end_matches(".xsd"));
    match number.filter(|it| it.starts_with(|c: char| c.is_ascii_digit())) {
        Some(number) if number != tree::VERSION => {
            let supported = tree::VERSION;
            let reason = format!("IDS `{number}` is not supported, only `{supported}`");
            Err(Error::new("XML", reason))
        }
        _ => Ok(()),
    }
}

/// A type that can be read from an element or attribute.
pub(crate) trait Read: Bindings + Sized {
    /// Returns none if the element stands for no variant of a choice.
    fn read(element: &Element) -> Option<Self>;
}

/// The type of a field: one value or a container of values.
pub(crate) trait ReadField: Sized {
    type Value: Read;

    fn read_field(binding: &Binding, element: &Element) -> Self;
}

impl<T: Read + Default> ReadField for T {
    type Value = T;

    fn read_field(binding: &Binding, element: &Element) -> Self {
        read_values(binding, binding.above, element, 1)
            .pop()
            .unwrap_or_default()
    }
}

impl<T: Read> ReadField for Option<T> {
    type Value = T;

    fn read_field(binding: &Binding, element: &Element) -> Self {
        read_values(binding, binding.above, element, 1).pop()
    }
}

impl<T: Read> ReadField for Vec<T> {
    type Value = T;

    fn read_field(binding: &Binding, element: &Element) -> Self {
        read_values(binding, binding.above, element, usize::MAX)
    }
}

/// Reads up to `most` values below `element`, to which the names `above` them lead.
fn read_values<T: Read>(
    binding: &Binding,
    above: &[&str],
    element: &Element,
    most: usize,
) -> Vec<T> {
    let [name, below @ ..] = above else {
        return read_last(binding, element, most);
    };
    // Of a repeated element that should exist only once, the first one counts.
    let is_repeated = binding.is_repeated() && below.is_empty();
    let children = element.children.iter();
    let found = children
        .filter(|it| it.name == *name)
        .take(if is_repeated { most } else { 1 });
    found
        .flat_map(|child| read_values(binding, below, child, most))
        .collect()
}

/// Reads up to `most` values directly in `holder`.
fn read_last<T: Read>(binding: &Binding, holder: &Element, most: usize) -> Vec<T> {
    let name = binding.last;
    let read_text = |text| T::read(&Element::with_text("", text));
    let mut children = holder.children.iter();
    if binding.words > 1 {
        // The attributes are `minOccurs` and `maxOccurs`, whose default in XML Schema is 1.
        let texts = name.split(' ').map(|name| {
            let mut children = holder.children.iter();
            let found = children.find(|it| it.name == name);
            let text = found.map(|found| found.text.trim_ascii());
            text.filter(|text| !text.is_empty()).unwrap_or("1")
        });
        let text = texts.collect::<Vec<_>>().join(" ");
        return read_text(text).into_iter().collect();
    }
    if binding.words == 1 {
        let Some(found) = children.find(|it| it.name == name) else {
            return Vec::new();
        };
        let words = found.text.split_ascii_whitespace();
        return words
            .filter_map(|word| read_text(word.to_owned()))
            .collect();
    }
    let variants = binding.inner;
    let found = children.filter(|it| match name {
        "*" => variant(variants, it).is_some(),
        name => it.name == name,
    });
    let values = found.take(most).filter_map(|found| T::read(found));
    values.collect()
}

impl Read for String {
    fn read(element: &Element) -> Option<Self> {
        Some(element.text.clone())
    }
}

impl<T: Read> Read for Box<T> {
    fn read(element: &Element) -> Option<Self> {
        T::read(element).map(Self::new)
    }
}
