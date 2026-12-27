//! XML as a tree of elements: parsing it, and writing it as Canonical XML 1.0.

use std::borrow::Cow;
use std::error::Error as _;

use quick_xml::NsReader;
use quick_xml::XmlVersion;
use quick_xml::encoding::{self, DetectedEncoding, detect_encoding};
use quick_xml::escape::unescape;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::{Namespace, NamespaceResolver, QName, ResolveResult};

use crate::Error;

/// How deep elements may be nested. Real files stay far below this. The limit turns a broken
/// file into an error instead of a stack overflow.
const MAX_DEPTH: usize = 64;

/// The namespace of IDS, which is the same in all versions.
pub(crate) const IDS: &str = "http://standards.buildingsmart.org/IDS";

/// The version of IDS that the library reads and writes. It is part of the address of the
/// schema.
pub(crate) const VERSION: &str = "1.0";

/// The namespaces with the prefixes that they have in the names of this module.
const NAMESPACES: [(&str, &str); 3] = [
    ("ids", IDS),
    ("xs", "http://www.w3.org/2001/XMLSchema"),
    ("xsi", "http://www.w3.org/2001/XMLSchema-instance"),
];

/// The name of the elements that have another namespace, or none.
const FOREIGN: &str = "{}";

/// An element, or an attribute, which is stored as a child whose name starts with `@`.
///
/// Names do not depend on the prefixes of the file. Those of IDS and the attributes without a
/// prefix are bare, e.g. `info` and `@name`. Others have the prefix `xs:` or `xsi:`. All other
/// elements are called [`FOREIGN`], and all other attributes are left out.
#[derive(Default)]
pub(crate) struct Element {
    pub(crate) name: Cow<'static, str>,
    /// All text directly in the element.
    pub(crate) text: String,
    pub(crate) children: Vec<Element>,
}

impl Element {
    pub(crate) fn new(name: impl Into<Cow<'static, str>>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// An attribute, or any element with only a text.
    pub(crate) fn with_text(name: impl Into<Cow<'static, str>>, text: String) -> Self {
        Self {
            text,
            ..Self::new(name)
        }
    }

    fn is_attribute(&self) -> bool {
        self.name.starts_with('@')
    }

    /// Follows `names` downwards and returns the last element. On each level, the first child
    /// with the name is used, or else a new one is added.
    pub(crate) fn descend(&mut self, names: &[&'static str]) -> &mut Self {
        names.iter().fold(self, |element, name| {
            let found = element.children.iter().position(|it| it.name == *name);
            let at = found.unwrap_or_else(|| {
                element.children.push(Self::new(*name));
                element.children.len() - 1
            });
            &mut element.children[at]
        })
    }
}

/// Parses a document into its root element.
///
/// Most errors are those of `quick-xml`. The others are about what it does not check, but a tree
/// needs: a limited depth and one root element, whose end tag is not missing.
pub(crate) fn parse(data: &[u8]) -> Result<Element, Error> {
    let text = decode(data)?;
    let mut reader = NsReader::from_str(&text);
    let config = reader.config_mut();
    config.expand_empty_elements = true;
    config.allow_dangling_amp = true;
    // The first entry is an artificial parent of the root element.
    let mut open = vec![Element::default()];
    loop {
        let event = reader.read_event();
        let event = event.map_err(|it| error_at(&text, reader.error_position(), reason(&it)))?;
        // The markup in an explanation is lost, but not its words.
        let explanation = open.iter().position(|it| it.name == "xs:documentation");
        let current = explanation.unwrap_or(open.len().saturating_sub(1));
        let Some(current) = open.get_mut(current) else {
            break;
        };
        match event {
            Event::Start(tag) => {
                if open.len() > MAX_DEPTH {
                    let reason = format!("elements nested deeper than {MAX_DEPTH}");
                    return Err(error_at(&text, reader.buffer_position(), reason));
                }
                let element = start(&tag, reader.resolver());
                let element =
                    element.map_err(|it| error_at(&text, reader.buffer_position(), reason(&it)))?;
                open.push(element);
            }
            Event::End(_) => {
                if let Some(closed) = open.pop()
                    && let Some(parent) = open.last_mut()
                {
                    parent.children.push(closed);
                }
            }
            Event::Text(text) => current.text.push_str(&text.xml10_content()),
            Event::CData(text) => current.text.push_str(&text.xml10_content()),
            Event::GeneralRef(entity) => push_entity(&mut current.text, &entity)
                .map_err(|it| error_at(&text, reader.buffer_position(), reason(&it)))?,
            Event::Eof => break,
            Event::Empty(_)
            | Event::Comment(_)
            | Event::Decl(_)
            | Event::PI(_)
            | Event::DocType(_) => {}
        }
    }
    let (Some(holder), None) = (open.pop(), open.pop()) else {
        return Err(Error::new("XML", "missing end tag"));
    };
    let mut roots = holder.children.into_iter();
    match (roots.next(), roots.next()) {
        (Some(root), None) => Ok(root),
        (None, _) => Err(Error::new("XML", "this is not an XML file")),
        (_, Some(_)) => Err(Error::new("XML", "more than one root element")),
    }
}

/// The text of a file. The declaration comes after UTF-8, because text that was decoded
/// before still has the declaration of its file.
fn decode(data: &[u8]) -> Result<Cow<'_, str>, Error> {
    let detected = detect_encoding(data);
    let detected = detected.filter(|it| !matches!(it, DetectedEncoding::AsciiCompatible));
    let (encoding, start) = if let Some(detected) = detected {
        (detected.encoding(), detected.bom_len())
    } else if let Ok(text) = str::from_utf8(data) {
        return Ok(text.into());
    } else if let Ok(Event::Decl(declaration)) =
        quick_xml::Reader::from_str(&String::from_utf8_lossy(data)).read_event()
        && let Some(encoding) = declaration.encoder()
    {
        (encoding, 0)
    } else {
        let reason = "not an XML file, or its encoding is not declared";
        return Err(Error::new("XML", reason));
    };
    let text = encoding::decode(&data[start..], encoding);
    text.map_err(|error| Error::new("XML", error.to_string()))
}

fn reason(error: &quick_xml::Error) -> String {
    // Only the source of the error says what is wrong.
    let source = error.source().map(ToString::to_string);
    source.unwrap_or_else(|| error.to_string())
}

/// An error at a position in the text, counted in bytes.
fn error_at(text: &str, position: u64, reason: impl Into<String>) -> Error {
    let position = usize::try_from(position).unwrap_or(usize::MAX);
    let before = text.bytes().take(position);
    let line = before.filter(|c| *c == b'\n').count() + 1;
    Error::new(format!("XML, line {line}"), reason)
}

/// The element of a start tag, with its attributes.
fn start(
    tag: &BytesStart<'_>,
    namespaces: &NamespaceResolver,
) -> Result<Element, quick_xml::Error> {
    let (namespace, local) = namespaces.resolve_element(tag.name());
    let namespace = declared(namespace)?;
    let mut element = Element::new(match namespace {
        ResolveResult::Bound(Namespace(IDS)) => local.as_ref().to_owned().into(),
        // Nobody reads these. A name without its namespace could be one of IDS.
        ResolveResult::Unbound => FOREIGN.into(),
        _ if is_foreign(&namespace) => FOREIGN.into(),
        _ => Cow::from(name(tag.name(), &namespace)),
    });
    for attribute in tag.attributes() {
        let attribute = attribute?;
        let (namespace, _) = namespaces.resolve_attribute(attribute.key);
        let namespace = declared(namespace)?;
        if attribute.key.as_namespace_binding().is_some() || is_foreign(&namespace) {
            continue;
        }
        let mut child = Element::new(format!("@{}", name(attribute.key, &namespace)));
        child.text = attribute.normalized_value(XmlVersion::Implicit1_0)?.into();
        // The only attribute whose text is a name, so that its prefix has to be resolved too.
        if element.name == "xs:restriction" && child.name == "@base" {
            let base = child.text.trim_ascii();
            let (namespace, _) = namespaces.resolve_element(QName(base));
            child.text = name(QName(base), &namespace);
        }
        element.children.push(child);
    }
    Ok(element)
}

/// An error if the file does not declare the prefix.
fn declared(namespace: ResolveResult<'_>) -> Result<ResolveResult<'_>, quick_xml::Error> {
    let known = Option::<Namespace<'_>>::try_from(namespace)?;
    Ok(known.map_or(ResolveResult::Unbound, ResolveResult::Bound))
}

/// Whether the namespace is known and none of [`NAMESPACES`].
fn is_foreign(namespace: &ResolveResult<'_>) -> bool {
    let ResolveResult::Bound(Namespace(uri)) = namespace else {
        return false;
    };
    NAMESPACES.iter().all(|(_, own)| own != uri)
}

/// A name with the prefix of this module, or else with its namespace in braces.
fn name(name: QName<'_>, namespace: &ResolveResult<'_>) -> String {
    let local = name.local_name();
    let local = local.as_ref();
    match namespace {
        ResolveResult::Unbound => local.to_owned(),
        // Only for the text of `base`, which stays as it is.
        ResolveResult::Unknown(_) => name.as_ref().to_owned(),
        ResolveResult::Bound(Namespace(uri)) => {
            let own = NAMESPACES.iter().find(|(_, own)| own == uri);
            own.map_or_else(
                // Short, because every restriction repeats an address that the file has once.
                || format!("{{{uri:.200}}}{local}"),
                |(own, _)| format!("{own}:{local}"),
            )
        }
    }
}

/// Adds the text that a reference such as `&amp;` or `&#x41;` stands for.
fn push_entity(text: &mut String, entity: &str) -> Result<(), quick_xml::Error> {
    text.push_str(&unescape(&format!("&{entity};"))?);
    Ok(())
}

/// Writes the root element with its namespaces as Canonical XML 1.0, with line breaks and
/// indentation between the elements.
///
/// The names of IDS get the prefix `ids:` like in the examples of buildingSMART.
pub(crate) fn write(root: &Element) -> String {
    let mut out = String::new();
    write_element(&mut out, root, 0);
    out
}

fn write_element(out: &mut String, element: &Element, depth: usize) {
    let is_own = !element.name.contains(':');
    let name = [if is_own { "ids:" } else { "" }, &element.name].concat();
    out.push('<');
    out.push_str(&name);
    if depth == 0 {
        for (prefix, namespace) in NAMESPACES {
            write_attribute(out, &format!("xmlns:{prefix}"), namespace);
        }
    }
    let attributes = element.children.iter().filter(|it| it.is_attribute());
    let mut attributes: Vec<_> = attributes.collect();
    attributes.sort_by(|a, b| a.name.cmp(&b.name));
    for attribute in attributes {
        write_attribute(out, &attribute.name[1..], &attribute.text);
    }
    out.push('>');
    for c in element.text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#xD;"),
            c => out.push(c),
        }
    }
    let mut children = element
        .children
        .iter()
        .filter(|it| !it.is_attribute())
        .peekable();
    if children.peek().is_some() {
        for child in children {
            write_line_break(out, depth + 1);
            write_element(out, child, depth + 1);
        }
        write_line_break(out, depth);
    }
    out.push_str("</");
    out.push_str(&name);
    out.push('>');
}

fn write_line_break(out: &mut String, depth: usize) {
    out.push('\n');
    out.push_str(&"  ".repeat(depth));
}

fn write_attribute(out: &mut String, name: &str, value: &str) {
    out.push(' ');
    out.push_str(name);
    out.push_str("=\"");
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            c => out.push(c),
        }
    }
    out.push('"');
}
