"""Before a file goes to a partner, it is checked. README.md explains each test."""

import re
from collections import Counter
from collections.abc import Callable
from typing import Any

import pytest
from bimrails_ids import (
    Document,
    Entity,
    Enumeration,
    Error,
    Facet,
    Info,
    Material,
    Restriction,
    Specification,
    Value,
    edit,
    find_all,
)
from hypothesis import assume, event, given, note, settings
from hypothesis import strategies as st
from ids_documents import TEXT
from ids_drafts import drafts, in_order, right
from ids_rules import Rules, place_of
from ids_schema import Schema
from ids_xml import find, parent, parse
from lxml import etree

# There are many rules to break, and the documents are small.
many = settings(max_examples=10 * settings().max_examples)


def _field(document: Document, path: str) -> object:
    """What the path of a notice leads to. A path does not name the kind of a choice."""
    value: object = document
    for name, number in re.findall(r"(\w+)(?:\[(\d+)\])?", path):
        while isinstance(value, Facet | Value):
            value = value.value
        value = getattr(value, name)
        if number:
            assert isinstance(value, tuple)
            value = value[int(number)]
    return value


@many
@given(data=st.data())
def test_notices_find_all_that_is_wrong(schema: Schema, data: st.DataObject):
    draft = data.draw(drafts())
    xml = draft.to_xml()
    note(xml)
    document = Document.from_xml(xml)
    assert document == in_order(draft)
    notices = document.notices()
    repeated = [it for it in notices if it.kind == "repeated"]
    wrong = [it for it in notices if it.kind != "repeated"]
    event("wrong" if wrong else "right")

    rules = Rules(xml, schema)
    assert {place_of(it.path) for it in wrong} == rules.places
    limits = {path for path, is_wrong in rules.limits.items() if is_wrong}
    assert {it.path for it in wrong if it.path in rules.limits} == limits
    ids = etree.fromstring(xml).xpath("//@identifier")
    assert [_field(document, it.path) for it in repeated] == [
        it for number, it in enumerate(ids) if it in ids[:number]
    ]
    for it in wrong:
        assert (it.kind == "missing") == (_field(document, it.path) in {None, ()})


@given(
    part=st.sampled_from(["(", "[a-", "(a|", "[^b-"]),
    count=st.sampled_from([1, 100, 100_000]),
)
def test_a_long_pattern_does_no_harm(part: str, count: int):
    # Python cannot catch a stack overflow.
    deep = Material(value=Restriction(base="xs:string", patterns=[part * count]))
    document = Document(specifications=[Specification(requirements=[deep])])
    assert any("patterns" in it.path for it in document.notices())


# The elements with a value, and the fields that have it.
VALUES = {
    "name": "name",
    "predefinedType": "predefined_type",
    "system": "system",
    "propertySet": "property_set",
    "baseName": "name",
    "value": "value",
}


def _values(facet: etree._Element) -> list[tuple[str, str]]:
    """The text and the field of each value that a facet allows, and of its attributes."""
    values = []
    for node in find(facet, ".//ids:simpleValue | .//xs:enumeration"):
        is_single = etree.QName(node).localname == "simpleValue"
        text = (node.text or "") if is_single else node.get("value", "")
        element = parent(node if is_single else parent(node))
        field = VALUES[etree.QName(element).localname]
        is_inner = parent(element) is not facet
        values.append((text, f"entity.{field}" if is_inner else field))
    names = {"dataType": "data_type"}
    values += [(text, names.get(it, it)) for it, text in facet.items()]
    return values


class _Reviewer:
    """Objects to some texts, and remembers the questions."""

    def __init__(self, wrong: set[str], answer: Callable[[str], object]) -> None:
        self.wrong = wrong
        self.answer = answer
        self.questions: list[tuple[str, str, Facet, Specification]] = []

    def objection(
        self, text: str, field: str, facet: Facet, specification: Specification
    ) -> Any:
        self.questions.append((text, field, facet, specification))
        return self.answer(text) if text in self.wrong else None


@given(data=st.data())
def test_a_reviewer_is_asked_about_every_value(data: st.DataObject):
    document = in_order(data.draw(right()))
    note(document)
    reviewer = _Reviewer(set(), str)
    assert document.notices(reviewer) == document.notices()

    # It gets each value with its place.
    expected: Counter[object] = Counter()
    root = parse(document.to_xml())
    nodes = find(root, "ids:specifications/ids:specification")
    for specification, node in zip(document.specifications, nodes, strict=True):
        facets = [*specification.applicability, *specification.requirements]
        parts = find(node, "ids:applicability/* | ids:requirements/*")
        for facet, part in zip(facets, parts, strict=True):
            expected.update((*it, facet, specification) for it in _values(part))
    # The other parts of a restriction are fields such as `value.base`.
    asked = [
        it for it in reviewer.questions if "." not in it[1].removeprefix("entity.")
    ]
    assert Counter(asked) == expected

    # Its objections are added to the other notices, and lead to what it was asked about.
    texts = sorted({text for text, *_ in reviewer.questions})
    assume(texts)  # A material can be empty.
    wrong = data.draw(st.sets(st.sampled_from(texts), min_size=1))
    reviewer = _Reviewer(wrong, "not {}".format)
    notices = document.notices(reviewer)
    objections = [it for it in notices if it.kind == "objection"]
    rest = tuple(it for it in notices if it not in objections)
    assert rest == document.notices()
    questions = [it for it in reviewer.questions if it[0] in wrong]
    for it, (text, field, facet, _) in zip(objections, questions, strict=True):
        assert it.text == f"not {text}"
        value = _field(document, it.path)
        assert text == (value.value if isinstance(value, Value) else value)
        place = re.fullmatch(r"(\w+\[\d+\]\.\w+\[\d+\])\.(.+)", it.path)
        assert place
        assert _field(document, place[1]) == facet
        names = re.sub(r"\[\d+\]", "", place[2])
        assert names.removesuffix(".enumerations.value") == field

    # Its exceptions are passed on.
    with pytest.raises(ZeroDivisionError):
        document.notices(_Reviewer(wrong, lambda _: 1 / 0))
    for mistake in [_Reviewer(wrong, len), object()]:
        with pytest.raises(TypeError):
            document.notices(mistake)  # ty: ignore[invalid-argument-type]


# Characters that XML forbids, even as a reference.
FORBIDDEN = st.sampled_from("\0\v\x1f\ufffe\uffff")
# Fields that the file cannot represent with these values.
IMPOSSIBLE = st.one_of(
    st.tuples(
        st.sampled_from(
            [
                (Info, "purpose"),
                (Specification, "description"),
                (Entity, "instructions"),
            ]
            + [(Restriction, "documentation"), (Enumeration, "value")]
        ),
        st.builds("{}{}{}".format, TEXT, FORBIDDEN, TEXT),
    ),
    st.tuples(
        st.just((Specification, "usage")), st.sampled_from(["", "1", "1 1 1", "1  1"])
    ),
    st.tuples(
        st.just((Specification, "ifc_versions")),
        st.sampled_from([[""], ["IFC4", "IFC 4"], ["IFC4\n"]]),
    ),
)


@given(data=st.data())
def test_what_xml_cannot_contain_is_an_error(data: st.DataObject):
    draft = data.draw(drafts())
    (kind, field), wrong = data.draw(IMPOSSIBLE)
    document = edit(draft, kind, lambda it: it.__replace__(**{field: wrong}))
    assume(find_all(document, kind))
    with pytest.raises(Error) as error:
        document.to_xml()
    # The error names the place, and `notices` has found the problem before.
    path = str(error.value).partition(":")[0]
    assert _field(document, path) in ([*wrong] if field == "ifc_versions" else [wrong])
    assert any(path.startswith(it.path) for it in document.notices())
