"""Before a file goes to a partner, it is checked. README.md explains each test."""

import re

import pytest
from bimrails_ids import (
    Document,
    Entity,
    Enumeration,
    Error,
    Facet,
    Info,
    Restriction,
    Specification,
    Value,
    edit,
    find_all,
)
from hypothesis import assume, event, given, note, settings
from hypothesis import strategies as st
from ids_documents import TEXT
from ids_drafts import drafts, in_order
from ids_rules import Rules, place_of
from ids_schemas import Schemas, Version, each_version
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


@each_version
@many
@given(data=st.data())
def test_notices_find_all_that_is_wrong(
    schemas: Schemas, version: Version, data: st.DataObject
):
    draft = data.draw(drafts(version))
    xml = draft.to_xml()
    note(xml)
    document, ignored = Document.from_xml(xml)
    assert ignored == ()
    assert document == in_order(draft)
    notices = document.notices()
    repeated = [it for it in notices if it.kind == "repeated"]
    wrong = [it for it in notices if it.kind != "repeated"]
    event("wrong" if wrong else "right")

    rules = Rules(xml, schemas.load(version))
    assert {place_of(it.path) for it in wrong} == rules.places
    limits = {path for path, is_wrong in rules.limits.items() if is_wrong}
    assert {it.path for it in wrong if it.path in rules.limits} == limits
    ids = etree.fromstring(xml).xpath("//@identifier")
    assert [_field(document, it.path) for it in repeated] == [
        it for number, it in enumerate(ids) if it in ids[:number]
    ]
    for it in wrong:
        assert (it.kind == "missing") == (_field(document, it.path) in {None, ()})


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


@each_version
@given(data=st.data())
def test_what_xml_cannot_contain_is_an_error(version: Version, data: st.DataObject):
    draft = data.draw(drafts(version))
    (kind, field), wrong = data.draw(IMPOSSIBLE)
    document = edit(draft, kind, lambda it: it.__replace__(**{field: wrong}))
    assume(find_all(document, kind))
    with pytest.raises(Error) as error:
        document.to_xml()
    # The error names the place, and `notices` has found the problem before.
    path = str(error.value).partition(":")[0]
    assert _field(document, path) in ([*wrong] if field == "ifc_versions" else [wrong])
    assert any(path.startswith(it.path) for it in document.notices())
