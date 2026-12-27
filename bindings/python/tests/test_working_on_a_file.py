"""A document is worked on until it is ready. README.md explains each test."""

import copy
import pickle
from collections.abc import Callable
from types import GetSetDescriptorType
from typing import Any, NamedTuple

import bimrails_ids
import pytest
from bimrails_ids import (
    Attribute,
    Classification,
    Document,
    Entity,
    Enumeration,
    Facet,
    Info,
    Material,
    Notice,
    PartOf,
    Property,
    Restriction,
    Specification,
    Value,
    edit,
    find_all,
)
from hypothesis import assume, event, given, note
from hypothesis import strategies as st
from ids_documents import TEXT, documents
from ids_drafts import drafts
from ids_schemas import IDS, VERSIONS, Schemas, Version, each_version
from ids_xml import SCHEMA_LOCATION, find, location, parse
from lxml import etree

Part = Document | Specification | Facet


class Kind(NamedTuple):
    """A class of the model, its elements, and one field that the test changes in it."""

    elements: str
    field: str
    # The attribute or element with the field, or nothing for the text of the element.
    place: str


_FACETS = "self::ids:{0}[parent::ids:applicability or parent::ids:requirements]"
KINDS: dict[type, Kind] = {
    Info: Kind("self::ids:info", "title", f"{{{IDS}}}title"),
    Specification: Kind("self::ids:specification", "name", "name"),
    Facet: Kind(_FACETS.format("*"), "instructions", "instructions"),
    Entity: Kind("self::ids:entity", "instructions", "instructions"),
    PartOf: Kind("self::ids:partOf", "relation", "relation"),
    Classification: Kind("self::ids:classification", "uri", "uri"),
    Attribute: Kind("self::ids:attribute", "cardinality", "cardinality"),
    Property: Kind("self::ids:property", "data_type", "dataType"),
    Material: Kind("self::ids:material", "instructions", "instructions"),
    Value: Kind("self::ids:simpleValue | self::xs:restriction", "value", ""),
    Restriction: Kind("self::xs:restriction", "base", "base"),
    Enumeration: Kind("self::xs:enumeration", "value", "value"),
}


def _get(value: Any, field: str) -> str | None:
    if isinstance(value, Value.Restriction):
        return None
    return getattr(value.value if isinstance(value, Facet) else value, field)


def _changed(value: Any, field: str, text: str) -> Any:
    if isinstance(value, Value):
        return Value.Simple(text) if isinstance(value, Value.Simple) else value
    if isinstance(value, Facet):
        return type(value)(value.value.__replace__(**{field: text}))
    return value.__replace__(**{field: text})


def _get_xml(node: etree._Element, place: str) -> str | None:
    if place.startswith("{"):
        return node.findtext(place)
    if not place:
        return (node.text or "") if etree.QName(node).namespace == IDS else None
    return node.get(place)


def _change_xml(node: etree._Element, place: str, text: str) -> None:
    child = node.find(place) if place.startswith("{") else node
    assert child is not None
    if place and child is node:
        node.set(place, text)
    elif etree.QName(node).namespace == IDS:
        child.text = text


def _any_part(
    document: Document, root: etree._Element, data: st.DataObject
) -> tuple[Part, etree._Element, Callable[[Any], Document]]:
    """A part of the document, its element, and how to put another part in its place."""
    specifications = document.specifications
    level = data.draw(st.sampled_from(["document", "specification", "facet"]))
    if level == "document" or not specifications:
        return document, root, lambda new: new
    number = data.draw(st.integers(0, len(specifications) - 1))
    specification = specifications[number]
    node = find(root, "ids:specifications/ids:specification")[number]

    def put(new: Specification) -> Document:
        rest = specifications[number + 1 :]
        return document.__replace__(
            specifications=[*specifications[:number], new, *rest]
        )

    field = data.draw(st.sampled_from(["applicability", "requirements"]))
    facets: tuple[Facet, ...] = getattr(specification, field)
    if level == "specification" or not facets:
        return specification, node, put
    at = data.draw(st.integers(0, len(facets) - 1))

    def put_facet(new: Facet) -> Document:
        changed: Any = {field: [*facets[:at], new, *facets[at + 1 :]]}
        return put(specification.__replace__(**changed))

    return facets[at], find(node, f"ids:{field}/*")[at], put_facet


@each_version
@given(data=st.data())
def test_a_change_applies_everywhere_and_to_nothing_else(
    schemas: Schemas, version: Version, data: st.DataObject
):
    xml = etree.tostring(data.draw(documents(schemas, version)))
    document, _ = Document.from_xml(xml)
    before = document.to_xml()
    root = parse(before)
    part, top, put = _any_part(document, root, data)
    cls = data.draw(st.sampled_from([*KINDS]))
    elements, field, place = KINDS[cls]
    text = data.draw(TEXT)
    note(f"{cls} in {part}")

    nodes = [it for _, it in etree.iterwalk(top) if find(it, elements)]
    found = find_all(part, cls)
    assert all(isinstance(it, cls) for it in found)
    assert [_get(it, field) for it in found] == [_get_xml(it, place) for it in nodes]

    # The number in the new text shows the order of the changes.
    count = 0

    def change(value: Any) -> Any:
        nonlocal count
        count += 1
        return _changed(value, field, f"{text}{count}")

    changed = put(edit(part, cls, change))
    assert count == len(nodes)
    for number, node in enumerate(nodes, 1):
        _change_xml(node, place, f"{text}{number}")
    assert changed.to_xml() == etree.tostring(root, method="c14n")
    assert document.to_xml() == before


@each_version
@given(data=st.data())
def test_another_version_has_the_same_content(
    schemas: Schemas, version: Version, data: st.DataObject
):
    xml = etree.tostring(data.draw(documents(schemas, version)))
    document, _ = Document.from_xml(xml)
    other = next(it for it in VERSIONS if it != version)
    converted = document.__replace__(version=other)

    # The versions only differ in the name of IFC 4.3.
    root = parse(document.to_xml())
    root.set(SCHEMA_LOCATION, location(other))
    old, new = {"1.0": ("IFC4X3", "IFC4X3_ADD2")}.get(other, ("IFC4X3_ADD2", "IFC4X3"))
    for node in root.iter(f"{{{IDS}}}specification"):
        names = node.get("ifcVersion", "").split()
        node.set("ifcVersion", " ".join(new if it == old else it for it in names))
    written = converted.to_xml()
    assert written == etree.tostring(root, method="c14n")
    assert schemas.load(other).errors(written) == {}
    assert Document.from_xml(written) == (converted, ())
    assert converted.__replace__(version=version) == document


def _names(kind: type) -> list[str]:
    """The fields of a class of the model."""
    names = [it for it in dir(kind) if not it.startswith("_")]
    return [it for it in names if isinstance(getattr(kind, it), GetSetDescriptorType)]


def _fields(value: object) -> dict[str, Any]:
    return {it: getattr(value, it) for it in _names(type(value))}


@each_version
@given(data=st.data())
def test_documents_behave_like_values(
    schemas: Schemas, version: Version, data: st.DataObject
):
    xml = etree.tostring(data.draw(documents(schemas, version)))
    document, _ = Document.from_xml(xml)
    twin, _ = Document.from_xml(xml)
    assert (document, hash(document)) == (twin, hash(twin))

    kind = data.draw(st.sampled_from([Document, Notice, *KINDS]))
    values = Document().notices() if kind is Notice else find_all(document, kind)
    if not values:
        return
    value: Any = data.draw(st.sampled_from(values))
    note(value)
    fields = _fields(value)
    for same in [
        copy.copy(value),
        copy.deepcopy(value),
        pickle.loads(pickle.dumps(value)),
        type(value)(**fields),
    ]:
        assert (type(same), same, hash(same)) == (type(value), value, hash(value))
        assert _fields(same) == fields

    text = repr(value)
    # Long lists are abbreviated.
    if " values>" not in text:
        assert eval(text, vars(bimrails_ids)) == value
    event(f"abbreviated: {' values>' in text}")

    # A list replaces a tuple, and a text or content stands for the value around it.
    field = data.draw(st.sampled_from([*fields]))
    with pytest.raises(AttributeError):
        setattr(value, field, fields[field])
    if isinstance(value, Facet | Value | Notice):
        return
    donor = _fields(data.draw(st.sampled_from(values)))[field]
    changed = value.__replace__(**{field: _short(donor)})
    assert _fields(changed) == fields | {field: donor}
    assert (changed == value) == (donor == fields[field])
    assert _fields(value) == fields


def _short(value: Any) -> Any:
    """The same value, written as short as the library allows it."""
    if isinstance(value, tuple):
        return [_short(it) for it in value]
    if isinstance(value, Enumeration) and value.documentation is None:
        return value.value
    return value.value if isinstance(value, Facet | Value) else value


@given(data=st.data())
def test_mistakes_in_the_code_raise_a_type_error(data: st.DataObject):
    kind = data.draw(st.sampled_from([Document, *KINDS]))
    field = data.draw(st.sampled_from(_names(kind)))
    document = data.draw(drafts("1.0"))
    assume(find_all(document, Entity))
    calls: list[Callable[[], object]] = [
        lambda: kind(**{field: object()}),
        lambda: kind(**{f"{field}s": None}),
        lambda: edit("IFCWALL", kind, lambda it: it),
        lambda: find_all([document], kind),
        lambda: find_all(document, Facet.Entity),
        lambda: edit(document, str, str.upper),
        lambda: edit(document, Entity, lambda _: object()),
    ]
    for call in calls:
        with pytest.raises(TypeError):
            call()
