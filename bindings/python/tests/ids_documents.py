"""Hypothesis strategy for IDS files that are valid by their XSD.

Every element, attribute and value is drawn from its declaration in the schema,
independently of the model of the library.
"""

from functools import cache
from typing import Any, TypeAlias

from hypothesis import strategies as st
from ids_schemas import IDS, XS, XSI, Schemas, Version
from ids_xml import RESTRICTION, SCHEMA_LOCATION, location
from lxml import etree
from xmlschema.validators import XsdElement, XsdGroup, XsdList, XsdUnion

# An element, group, attribute or type of a schema. It is `Any` because the
# annotations of xmlschema do not distinguish simple and complex types.
Component: TypeAlias = Any

# How much of its optional content an element gets, in tenths.
FILL = st.sampled_from([1, 5, 9])

# All characters of XML 1.0, with a preference for those with a special meaning.
TEXT = st.text(
    st.sampled_from("aB0&<>\"' \t\n\r\u00a0ä€😀")
    | st.characters(
        codec="utf-8",
        exclude_categories=["Cc", "Cs"],
        exclude_characters="\ufffe\uffff",
    ),
    max_size=12,
)
ASCII = st.characters(min_codepoint=0x20, max_codepoint=0x7E)
ZONE = st.sampled_from(["", "Z", "+01:00", "-14:00"])
SPACE = st.sampled_from([" ", "  ", "\n", " \t"])

# The prefixes for the namespaces of IDS and XML Schema.
PREFIXES = st.sampled_from([(None, "xs"), ("ids", "xs"), ("i", "xsd"), ("ids", None)])

BASES = ["string", "double", "integer", "boolean", "date", "dateTime", "time"]
BASES += ["duration", "decimal", "float", "anyURI", "token"]
# What `DataTypes.md` of the IDS documentation lists for a restriction. The schema of IDS
# allows everything that XML Schema has, and also a limit that is there twice.
LIMITS = ["minInclusive", "minExclusive", "maxInclusive", "maxExclusive"]
LENGTHS = ["length", "minLength", "maxLength"]
SEVERAL = ["enumeration", "pattern"]


def _spaced(texts: st.SearchStrategy[str]) -> st.SearchStrategy[str]:
    """The texts, some with white space around them that has no meaning."""
    space = st.just("") | SPACE
    return st.tuples(space, texts, space).map("".join)


def _primitives(name: str) -> st.SearchStrategy[str]:
    """Valid values of a type of XML Schema."""
    match name:
        case "decimal":
            return _spaced(st.integers(0, 3).map(str))
        case "date":
            return st.builds("{}{}".format, st.dates(), ZONE)
        case "anyURI":
            return st.from_regex(
                r"(https://b\.de/)?[a-zÀ-ÿ0-9 ]*(%20)?(#a)?", fullmatch=True
            )
    return TEXT


@cache
def _values(simple: Component) -> st.SearchStrategy[str]:
    """Valid values of a simple type."""
    if isinstance(simple, XsdUnion):
        return st.one_of([_values(member) for member in simple.member_types])
    if isinstance(simple, XsdList):
        # The schema also allows a specification for no version of IFC, which makes no sense.
        items = st.lists(_values(simple.item_type), min_size=1, max_size=3)
        return _spaced(st.builds(str.join, SPACE, items))
    if simple.enumeration:
        return st.sampled_from([str(value) for value in simple.enumeration])
    if simple.patterns:
        pattern = simple.patterns.patterns[0]
        texts = st.from_regex(pattern, fullmatch=True, alphabet=ASCII)
        return texts.filter(simple.is_valid)
    return _primitives(simple.primitive_type.local_name)


class _Builder:
    """Draws one file. The entry point is `element`."""

    def __init__(self, draw: st.DrawFn, prefix: str | None) -> None:
        self.draw = draw
        self.prefix = prefix

    def some(self, fill: int) -> bool:
        """Whether to add optional content: yes in `fill` out of ten cases."""
        return self.draw(st.integers(0, 9)) >= 10 - fill

    def element(self, node: etree._Element, declaration: Component) -> None:
        """Fills an element."""
        if node.tag == RESTRICTION:
            self.restriction(node)
            return
        # Some elements are almost complete, so that all their parts occur together.
        fill = self.draw(FILL)
        for name, attribute in declaration.attributes.items():
            if attribute.use == "required" or self.some(fill):
                node.set(name, self.draw(_values(attribute.type)))
        if declaration.type.is_simple():
            node.text = self.draw(_values(declaration.type))
        else:
            self.group(node, declaration.type.content, fill)

    def group(self, node: etree._Element, group: Component, fill: int) -> None:
        for _ in range(self.occurrences(group, fill)):
            parts = list(group)
            if group.model == "choice":
                parts = [self.draw(st.sampled_from(parts))]
            for part in parts:
                if isinstance(part, XsdGroup):
                    self.group(node, part, fill)
                    continue
                assert isinstance(part, XsdElement)
                for _ in range(self.occurrences(part, fill)):
                    self.element(etree.SubElement(node, str(part.name)), part)

    def occurrences(self, part: Component, fill: int) -> int:
        count = part.min_occurs
        limit = count + 2
        if part.max_occurs is not None:
            limit = min(limit, part.max_occurs)
        while count < limit and self.some(fill):
            count += 1
        return count

    def restriction(self, node: etree._Element) -> None:
        if self.some(9):
            base = self.draw(st.sampled_from(BASES))
            node.set("base", f"{self.prefix}:{base}" if self.prefix else base)
        self.documentation(node)
        once = st.lists(st.sampled_from(LIMITS + LENGTHS), unique=True, max_size=2)
        several = st.lists(st.sampled_from(SEVERAL), max_size=3)
        names = self.draw(st.builds(list.__add__, once, several))
        for name in self.draw(st.permutations(names)):
            limit = etree.SubElement(node, f"{{{XS}}}{name}")
            number = st.integers(0, 99).map(str)
            limit.set("value", self.draw(number if name in LENGTHS else TEXT))
            if name == "enumeration":
                self.documentation(limit)

    def documentation(self, node: etree._Element) -> None:
        if self.some(2):
            annotation = etree.SubElement(node, f"{{{XS}}}annotation")
            documentation = etree.SubElement(annotation, f"{{{XS}}}documentation")
            documentation.text = self.draw(TEXT)


@st.composite
def documents(draw: st.DrawFn, schemas: Schemas, version: Version) -> etree._Element:
    """Files of a version."""
    own, other = draw(PREFIXES)
    namespaces = {own: IDS, other: XS, "xsi": XSI}
    root = etree.Element(f"{{{IDS}}}ids", nsmap=namespaces)
    # The schema does not require the only place where a file can name its version.
    if version != "1.0" or draw(st.booleans()):
        root.set(SCHEMA_LOCATION, location(version))
    _Builder(draw, other).element(root, schemas.load(version).root)
    return root
