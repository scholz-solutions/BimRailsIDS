"""A file comes from a partner or goes to one. README.md explains each test."""

import copy
import re

import pytest
from bimrails_ids import Document, Error, Material, Restriction, Specification
from hypothesis import assume, given, note
from hypothesis import strategies as st
from ids_documents import documents
from ids_drafts import in_order
from ids_schema import IDS, XS, Schema
from ids_xml import (
    RESTRICTION,
    SCHEMA_LOCATION,
    content,
    has_text,
    location,
    parse,
)
from lxml import etree

XML = "http://www.w3.org/XML/1998/namespace"

# What no XML parser accepts inside of an element.
WRONG_XML = [
    "&unknown;",
    "&#0;",
    '<a b="1" b="2"/>',
    '<a b="1 & 2"/>',
    "<a b=1/>",
    "</a>",
]


def _written(document: Document, schema: Schema) -> bytes:
    """The file of a valid document, after the checks that do not need its source."""
    xml = document.to_xml()
    assert xml == etree.tostring(etree.fromstring(xml), method="c14n")
    assert etree.fromstring(xml).get(SCHEMA_LOCATION) == location("1.0")
    assert schema.errors(xml) == {}
    assert Document.from_xml(xml) == document
    return xml


@given(data=st.data())
def test_nothing_in_a_file_is_lost(schema: Schema, data: st.DataObject):
    source = data.draw(documents(schema))
    # Programs write a file with or without line breaks and in several encodings.
    encoding = data.draw(
        st.sampled_from(["utf-8", "utf-8-sig", "utf-16", "iso-8859-1"])
    )
    name = encoding.removesuffix("-sig")
    text = etree.tostring(
        source,
        encoding="unicode",
        pretty_print=data.draw(st.booleans()),
        doctype=f'<?xml version="1.0" encoding="{name}"?>',
    )
    text = text.replace(
        "</", data.draw(st.sampled_from(["", "<!-- a --><?b c?>"])) + "</"
    )
    # lxml would drop the tag characters (U+E0000 to U+E007F) here.
    xml = text.encode(encoding, "xmlcharrefreplace")
    # A few letters in Latin-1 can also be UTF-8, which the library tries first.
    is_other = xml.isascii() or "\ufffd" in xml.decode("utf-8", "replace")
    assume(encoding != "iso-8859-1" or is_other)
    note(xml)
    assert schema.errors(xml) == {}
    document = Document.from_xml(xml)
    assert content(parse(_written(document, schema))) == content(source)


# Elements that can occur several times, or whose children can, so that another one is not
# unknown.
LISTS = {f"{{{IDS}}}{it}" for it in ["specifications", "applicability", "requirements"]}
LISTS |= {f"{{{XS}}}enumeration", f"{{{XS}}}pattern"}
# XML Schema allows these in a restriction, but `DataTypes.md` of IDS does not have them.
UNSUPPORTED = ["totalDigits", "fractionDigits", "whiteSpace", "simpleType"]


def _is_single(node: etree._Element) -> bool:
    """Whether a second element like this one next to it is not allowed."""
    above = next(node.iterancestors(), None)
    return above is not None and above.tag not in LISTS and node.tag not in LISTS


def _add_unknown(data: st.DataObject, node: etree._Element) -> None:
    """Adds something to the element that IDS does not have there."""
    kinds = ["element", "attribute"]
    kinds += [] if has_text(node) else ["text"]
    kinds += ["second"] if _is_single(node) else []
    kinds += ["unsupported"] if node.tag == RESTRICTION else []
    match data.draw(st.sampled_from(kinds)):
        case "element":
            names = ["{urn:vendor}cost", f"{{{IDS}}}cost", f"{{{IDS}}}ids"]
            # lxml cannot write an element without a namespace into a default one.
            names += [] if None in node.nsmap else ["cost"]
            new = etree.Element(data.draw(st.sampled_from(names)))
            etree.SubElement(new, "{urn:vendor}part", unit="m").text = "3"
            node.insert(data.draw(st.integers(0, len(node))), new)
        case "attribute":
            names = ["{urn:vendor}id", "id", f"{{{XML}}}lang", f"{{{IDS}}}name"]
            name = data.draw(st.sampled_from(names))
            node.set(name, "7")
        case "text":
            texts = [node, *node]
            chosen = data.draw(st.sampled_from(texts))
            if chosen is node:
                node.text = "stray"
            else:
                chosen.tail = "stray"
        case "second":
            new = copy.deepcopy(node)
            new.tail = None
            node.addnext(new)
        case _:
            name = data.draw(st.sampled_from(UNSUPPORTED))
            etree.SubElement(node, f"{{{XS}}}{name}", value="2")


@given(data=st.data())
def test_unknown_content_does_no_harm(schema: Schema, data: st.DataObject):
    source = data.draw(documents(schema))
    known = Document.from_xml(etree.tostring(source))
    nodes = data.draw(
        st.lists(st.sampled_from([*source.iter()]), min_size=1, max_size=5, unique=True)
    )
    for node in nodes:
        _add_unknown(data, node)
    xml = etree.tostring(source)
    note(xml)
    assert Document.from_xml(xml) == known


@given(data=st.data())
def test_small_errors_in_the_xml_are_accepted(schema: Schema, data: st.DataObject):
    source = data.draw(documents(schema))
    xml = etree.tostring(source, method="c14n").decode()
    # Programs may write the parts of an element in another order.
    for node in source.iter():
        if node.tag not in LISTS and node.tag != RESTRICTION:
            node[:] = data.draw(st.permutations([*node]))
    damaged = etree.tostring(source, method="c14n").decode()
    # Without a `;` before the next tag, a `&` cannot start a reference. In an attribute, it is
    # an error.
    damaged = re.sub(r"&amp;(?=[^&;<>\"]*<)", "&", damaged)
    ends = [match.start() for match in re.finditer("</", damaged)]
    for end in sorted(data.draw(st.sets(st.sampled_from(ends))), reverse=True):
        damaged = damaged[:end] + "<!-- a -- b -->" + damaged[end:]
    damaged += data.draw(st.sampled_from(["", "\0", "text"]))
    note(damaged)
    assert Document.from_xml(damaged.encode()) == Document.from_xml(xml.encode())


@given(data=st.data())
def test_a_damaged_file_does_no_harm(schema: Schema, data: st.DataObject):
    source = data.draw(documents(schema))
    other = data.draw(st.sampled_from(["0.9.6", "0.9.7", "1.1", "2.0", "1.0.0"]))
    source.set(SCHEMA_LOCATION, location(other))
    with pytest.raises(Error, match=f"^XML: IDS `{re.escape(other)}`"):
        Document.from_xml(etree.tostring(source))

    source.set(SCHEMA_LOCATION, location("1.0"))
    encoding = data.draw(st.sampled_from(["utf-8", "utf-16"]))
    xml = etree.tostring(source, encoding=encoding)
    start = data.draw(st.integers(0, len(xml) - 1))
    with pytest.raises(Error, match=": "):
        Document.from_xml(xml[:start])
    with pytest.raises(Error, match=": "):
        Document.from_xml(data.draw(st.binary(max_size=40)))

    # Python cannot catch a stack overflow.
    part = data.draw(st.sampled_from(["(", "[a-", "(a|", "[^b-"]))
    pattern = part * data.draw(st.sampled_from([1, 100, 100_000]))
    deep = Material(value=Restriction(base="xs:string", patterns=[pattern]))
    specification = Specification(requirements=[deep])
    assert Document(specifications=[specification]).notices()

    # A quote in a text in quotes: nobody knows where the text ends.
    text = etree.tostring(source, encoding="unicode")
    quoted = [it.start(1) for it in re.finditer(r'<[^>]*?="([^"]*)"', text)]
    at = data.draw(st.sampled_from(quoted))
    with pytest.raises(Error, match=": "):
        Document.from_xml(f'{text[:at]}"{text[at:]}'.encode())

    # The errors of the XML parser are passed on.
    end = data.draw(st.sampled_from([it.start() for it in re.finditer("</", text)]))
    wrong = data.draw(st.sampled_from(WRONG_XML))
    with pytest.raises(Error, match="^XML, line "):
        Document.from_xml(f"{text[:end]}{wrong}{text[end:]}".encode())

    end = start + data.draw(st.integers(0, 20))
    new = data.draw(st.sampled_from([b"", b"<", b">", b"&", b'"', b"\xff", b"9" * 40]))
    damaged = xml[:start] + new + xml[end:]
    note(damaged)
    try:
        document = Document.from_xml(damaged)
        written = document.to_xml()
    except Error:
        return
    assert Document.from_xml(written) == in_order(document)
