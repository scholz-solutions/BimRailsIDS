"""What a file contains, read with lxml and not with the library."""

import re
from typing import Any, TypeAlias

from ids_schemas import IDS, XS, XSI
from lxml import etree

NAMESPACES = {"": IDS, "ids": IDS, "xs": XS, "xsi": XSI}
SCHEMA_LOCATION = f"{{{XSI}}}schemaLocation"
APPLICABILITY = f"{{{IDS}}}applicability"
RESTRICTION = f"{{{XS}}}restriction"
# The elements with a text. In all others, white space means nothing.
TEXTS = {f"{{{IDS}}}simpleValue", f"{{{XS}}}documentation"}
INFO = f"{{{IDS}}}info"

# The name of an element, its attributes, its text and its children.
Content: TypeAlias = tuple[str, dict[str, str], str, list[Any]]

# A name in the path of a notice: the `@` of an attribute, the namespace or its prefix,
# the local name and the number.
STEP = re.compile(r"(@?)(?:\{(.*?)\}|(\w+):)?([\w.-]+)((?:\[\d+\])?)(?=/|$)")


def parse(xml: bytes) -> etree._Element:
    """The root element, without comments and processing instructions."""
    return etree.fromstring(xml, etree.XMLParser(remove_comments=True, remove_pis=True))


def location(version: str) -> str:
    """The attribute `xsi:schemaLocation` of the files of a version."""
    return f"{IDS} {IDS}/{version}/ids.xsd"


def parent(node: etree._Element) -> etree._Element:
    """The element that contains another one."""
    return next(node.iterancestors())


def find(node: etree._Element, path: str) -> list[etree._Element]:
    """The elements that an XPath with the prefixes `ids:` and `xs:` leads to."""
    found: Any = node.xpath(path, namespaces={"ids": IDS, "xs": XS})
    return found


def direct_text(node: etree._Element) -> str:
    """The text directly in an element."""
    return "".join([node.text or "", *(it.tail or "" for it in node)])


def has_text(node: etree._Element) -> bool:
    """Whether the element is one with a text."""
    above = next(node.iterancestors(), None)
    return node.tag in TEXTS or (above is not None and above.tag == INFO)


def _attributes(node: etree._Element) -> dict[str, str]:
    values = {str(it): str(text) for it, text in node.items() if it != SCHEMA_LOCATION}
    if "ifcVersion" in values:
        values["ifcVersion"] = " ".join(values["ifcVersion"].split())
    if node.tag == APPLICABILITY:
        for name in ("minOccurs", "maxOccurs"):
            values[name] = values.get(name, "1").strip()
    if node.tag == RESTRICTION and "base" in values:
        prefix, _, name = values["base"].strip().rpartition(":")
        values["base"] = f"{{{node.nsmap[prefix or None]}}}{name}"
    return values


def content(node: etree._Element) -> Content:
    """All that an element says, without what has no meaning.

    That is the choice of the prefixes, white space between the elements, comments, the
    default of `minOccurs` and `maxOccurs`, an empty list of requirements, and the order
    of the different kinds of limits in a restriction.
    """
    children = [content(it) for it in node]
    children = [it for it in children if it != (f"{{{IDS}}}requirements", {}, "", [])]
    if node.tag == RESTRICTION:
        children.sort(key=lambda it: it[0])
    text = direct_text(node)
    text = text if has_text(node) else text.strip()
    return str(node.tag), _attributes(node), text, children


def places(root: etree._Element, path: str) -> list[tuple[etree._Element, str]]:
    """What the path of a notice leads to: an element, or an attribute or text of it."""
    path, _, _ = path.partition("/text()")

    def step(match: re.Match[str]) -> str:
        at, uri, prefix, name, number = match.groups()
        # Only attributes without a prefix have no namespace.
        uri = NAMESPACES[prefix or ""] if uri is None and (prefix or not at) else uri
        return f"{at}{{{uri}}}{name}{number}" if uri else f"{at}{name}{number}"

    found: Any = etree.ETXPath("/" + STEP.sub(step, path))(root)
    return [
        (it.getparent(), str(it.attrname)) if hasattr(it, "attrname") else (it, "")
        for it in found
    ]
