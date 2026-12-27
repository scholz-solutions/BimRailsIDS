use super::binding::{Binding, Bindings, variant};
use super::tree::{self, Element};
use crate::Error;
use crate::format::wrong_char;
use crate::model::Document;
use crate::node::{Node, Path};

impl Document {
    /// Writes the document as IDS XML.
    ///
    /// A document can be saved while it is still incomplete, and
    /// [`from_xml`](Self::from_xml) reads all of it again. [`notices`](Self::notices) says
    /// what is missing or wrong. A text that means a known value in the file is read as this
    /// value, e.g. the usage `1 unbounded` as `required`, and so is a base with spaces around
    /// it.
    ///
    /// The output is Canonical XML 1.0: UTF-8 without an XML declaration, empty elements as
    /// start and end tag, and sorted attributes in double quotes. The facets of an
    /// applicability are written in the order that XML requires, which is that of the
    /// variants of [`Facet`](crate::model::Facet).
    ///
    /// # Errors
    ///
    /// If XML cannot represent the content. This is the case for characters that XML does
    /// not allow, such as most control characters, for an IFC version that is empty or
    /// contains white space, and for a usage outside of IDS that is not two words.
    pub fn to_xml(&self) -> Result<String, Error> {
        let mut root = Element::new("ids");
        let location = format!("{ids} {ids}/{}/ids.xsd", tree::VERSION, ids = tree::IDS);
        root.children
            .push(Element::with_text("@xsi:schemaLocation", location));
        write(self, Self::BINDINGS, &mut root, &Path::Document)?;
        Ok(tree::write(&root))
    }
}

/// Writes a value into `element`. A choice adds a child element.
fn write(
    node: &dyn Node,
    bindings: &[Binding],
    element: &mut Element,
    path: &Path<'_>,
) -> Result<(), Error> {
    if let Some(text) = node.text() {
        if let Some(reason) = wrong_char(text) {
            return Err(Error::new(path.to_string(), reason));
        }
        text.clone_into(&mut element.text);
    }
    for (member, slot) in node.parts() {
        // A choice has bindings for all variants, but only one of them is a part.
        let mut own = bindings.iter();
        let Some(binding) = own.find(|it| it.member.name == member.name) else {
            continue;
        };
        let (path, values) = (path.of_member(member), slot.values());
        if values.is_empty() {
            continue;
        }
        if binding.words > 0 {
            write_words(binding, &values, element.descend(binding.above), &path)?;
            continue;
        }
        for (number, value) in values.into_iter().enumerate() {
            let path = path.of_value(member, number);
            if binding.last == "*" {
                write(value, binding.inner, element.descend(binding.above), &path)?;
                continue;
            }
            let mut child = Element::new(binding.last);
            write(value, binding.inner, &mut child, &path)?;
            if let (true, [above @ .., own]) = (binding.is_repeated(), binding.above) {
                let mut holder = Element::new(*own);
                holder.children.push(child);
                element.descend(above).children.push(holder);
            } else {
                element.descend(binding.above).children.push(child);
            }
        }
        if binding.is_sorted {
            let children = &mut element.descend(binding.above).children;
            children.sort_by_key(|child| variant(binding.inner, child));
        }
    }
    Ok(())
}

/// Writes values into attributes: several into one, or one whose words belong to several.
fn write_words(
    binding: &Binding,
    values: &[&dyn Node],
    holder: &mut Element,
    path: &Path<'_>,
) -> Result<(), Error> {
    let mut texts = Vec::new();
    for (number, value) in values.iter().enumerate() {
        let mut element = Element::default();
        let path = path.of_value(binding.member, number);
        write(*value, &[], &mut element, &path)?;
        let text = element.text;
        let known = binding.texts.iter().find(|(own, _)| *own == text);
        let text = known.map_or(text, |(_, text)| (*text).to_owned());
        let words = text.split(' ');
        if words.clone().count() != binding.words || !words.eq(text.split_ascii_whitespace()) {
            let options = value.options().unwrap_or_default().join("`, `");
            let words = if binding.words == 1 { "word" } else { "words" };
            let reason = format!(
                "{text:?} is neither one of `{options}` nor {} {words}",
                binding.words
            );
            return Err(Error::new(path.to_string(), reason));
        }
        texts.push(text);
    }
    let text = texts.join(" ");
    let names = binding.last.split(' ');
    let texts = text.splitn(names.clone().count(), ' ');
    let attributes = names.zip(texts.map(str::to_owned));
    let attributes = attributes.map(|(name, text)| Element::with_text(name, text));
    holder.children.extend(attributes);
    Ok(())
}
