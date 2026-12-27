//! Writes the model as IDS XML.

use super::binding::{Binding, variant};
use super::tree::{self, Element};
use crate::Error;
use crate::format::is_xml_char;
use crate::model::Document;
use crate::node::{Node, Path};
use crate::rules::{Cx, Member};

impl Document {
    /// Writes the document as IDS XML in its version.
    ///
    /// A document can be saved while it is still incomplete, and
    /// [`from_xml`](Self::from_xml) reads all of it again. [`notices`](Self::notices) says
    /// what is missing or wrong. A text that means a known value in the file is read as this
    /// value, e.g. the usage `1 unbounded` as `required`.
    ///
    /// The output is Canonical XML 1.0: UTF-8 without an XML declaration, empty elements as
    /// start and end tag, and sorted attributes in double quotes. The facets of an
    /// applicability are written in the order that XML requires, which is that of the
    /// variants of [`Facet`](crate::model::Facet).
    ///
    /// # Errors
    ///
    /// If XML cannot represent the content. This is the case for control characters, for an
    /// IFC version that is empty or contains a space, and for a usage outside of IDS that is
    /// not two words.
    pub fn to_xml(&self) -> Result<String, Error> {
        check(self, &Path::Document)?;
        let mut root = Element::new("ids");
        let location = format!("{ids} {ids}/{}/ids.xsd", self.version, ids = tree::IDS);
        root.children
            .push(Element::with_text("@xsi:schemaLocation", location));
        self.write(&mut root, &Cx::new(self.version));
        Ok(tree::write(&root))
    }
}

/// Finds a text that would not be the same after reading it again.
fn check(node: &dyn Node, path: &Path<'_>) -> Result<(), Error> {
    for (member, slot) in node.parts() {
        let path = path.of_member(member);
        for (number, value) in slot.values().into_iter().enumerate() {
            let path = path.of_value(member, number);
            check(value, &path)?;
            if let Some(text) = value.text() {
                check_text(member, value, text)
                    .map_err(|reason| Error::new(path.to_string(), reason))?;
            }
        }
    }
    Ok(())
}

fn check_text(member: &Member, value: &dyn Node, text: &str) -> Result<(), String> {
    if let Some(wrong) = text.chars().find(|c| !is_xml_char(*c)) {
        return Err(format!("XML cannot contain the character {wrong:?}"));
    }
    // The file has other texts for the values that IDS has.
    let options = value.options().unwrap_or_default();
    let count = member.words;
    let words = text.split(' ');
    let is_right = words.clone().count() == count && words.eq(text.split_ascii_whitespace());
    if count == 0 || options.contains(&text) || is_right {
        return Ok(());
    }
    let words = if count == 1 { "word" } else { "words" };
    let options = options.join("`, `");
    Err(format!(
        "{text:?} is neither one of `{options}` nor {count} {words}"
    ))
}

/// A type that can be written into an element. A choice adds a child element.
pub(crate) trait Write {
    fn write(&self, element: &mut Element, cx: &Cx<'_>);
}

/// The values of a field to write.
pub(crate) trait WriteField {
    fn values(&self) -> Vec<&dyn Write>;
}

impl<T: Write> WriteField for T {
    fn values(&self) -> Vec<&dyn Write> {
        vec![self]
    }
}

impl<T: Write> WriteField for Option<T> {
    fn values(&self) -> Vec<&dyn Write> {
        self.iter().map(|value| value as &dyn Write).collect()
    }
}

impl<T: Write> WriteField for Vec<T> {
    fn values(&self) -> Vec<&dyn Write> {
        self.iter().map(|value| value as &dyn Write).collect()
    }
}

/// Writes the fields of a struct into `element`.
pub(crate) fn write_struct(
    bindings: &[Binding],
    fields: &[&dyn WriteField],
    element: &mut Element,
    cx: &Cx<'_>,
) {
    for (binding, field) in bindings.iter().zip(fields) {
        write_member(binding, &field.values(), element, cx);
    }
}

/// Writes the values of a field, or that of a variant, into `element`.
pub(crate) fn write_member(
    binding: &Binding,
    values: &[&dyn Write],
    element: &mut Element,
    cx: &Cx<'_>,
) {
    if values.is_empty() {
        return;
    }
    let cx = &binding.member.cx(cx);
    let (above, last) = binding.split_path();
    if binding.member.words > 0 {
        write_words(last, values, element.descend(above), cx);
        return;
    }
    for value in values {
        if last == "*" {
            value.write(element.descend(above), cx);
            continue;
        }
        let mut child = Element::new(last);
        value.write(&mut child, cx);
        if let (true, [above @ .., own]) = (binding.is_repeated(), above) {
            let mut holder = Element::new(*own);
            holder.children.push(child);
            element.descend(above).children.push(holder);
        } else {
            element.descend(above).children.push(child);
        }
    }
    if binding.is_sorted {
        let variants = (binding.variants)();
        let children = &mut element.descend(above).children;
        children.sort_by_key(|child| variant(variants, child));
    }
}

/// Writes values into attributes: several into one, or one whose words belong to several.
fn write_words(names: &'static str, values: &[&dyn Write], holder: &mut Element, cx: &Cx<'_>) {
    let texts = values.iter().map(|value| {
        let mut element = Element::default();
        value.write(&mut element, cx);
        element.text
    });
    let text = texts.collect::<Vec<_>>().join(" ");
    let count = names.split(' ').count();
    for (name, text) in names.split(' ').zip(text.splitn(count, ' ')) {
        holder
            .children
            .push(Element::with_text(name, text.to_owned()));
    }
}

impl Write for String {
    fn write(&self, element: &mut Element, _: &Cx<'_>) {
        self.clone_into(&mut element.text);
    }
}

impl<T: Write> Write for Box<T> {
    fn write(&self, element: &mut Element, cx: &Cx<'_>) {
        (**self).write(element, cx);
    }
}
