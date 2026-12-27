"""The rules of IDS that only its documentation has, checked in a file with lxml.

`notices` has to find the same as this module and the schema. The sources are
the user manual (<https://github.com/buildingSMART/IDS/tree/development/Documentation/UserManual>),
`DataTypes.md` and `developer-guide.md` in the folder next to it, and the messages of the
IDS-Audit-tool (<https://github.com/buildingSMART/IDS-Audit-tool>).
"""

import re
from functools import cache

import xmlschema
from elementpath.regex import RegexError, translate_pattern
from ids_schema import IDS, XS, Schema
from ids_xml import RESTRICTION, find, parent
from lxml import etree

# "Optionality" in `developer-guide.md`: `minOccurs` and `maxOccurs`.
REQUIRED, OPTIONAL, PROHIBITED = ("1", "unbounded"), ("0", "unbounded"), ("0", "0")

# The rows with a tick in the tables of the user manual, e.g. in `property-facet.md`: which
# of the parts `dataType` and `value` a facet has with a cardinality.
ROWS = {
    kind: {
        "required": ["", "value"],
        "optional": ["value"],
        "prohibited": ["", "value"],
    }
    for kind in ["attribute", "classification", "material"]
}
ROWS["partOf"] = {"required": [""], "prohibited": [""]}
ROWS["property"] = {
    "required": ["", "dataType", "dataType value"],
    "optional": ["dataType", "dataType value"],
    "prohibited": [""],
}

# The elements with a name of something in the model.
NAMES = ["name", "system", "propertySet", "baseName"]
# What the library calls the elements with a value, if not the same.
FIELDS = {"propertySet": "property_set", "baseName": "name"}
# The elements that contain the specifications and facets.
LISTS = {"specifications", "applicability", "requirements"}

# "XML base types" in `DataTypes.md`: how a value looks, and what a restriction can have.
_ZONE = r"(Z|[+-]\d{2}:\d{2})?"
_NUMBER = r"[-+]?[0-9]*\.?[0-9]*"
LITERALS = {
    "boolean": "true|false|0|1",
    "date": rf"\d{{4}}-\d{{2}}-\d{{2}}{_ZONE}",
    "dateTime": rf"\d{{4}}-\d{{2}}-\d{{2}}T\d{{2}}:\d{{2}}:\d{{2}}(\.\d+)?{_ZONE}",
    "double": rf"{_NUMBER}([eE][-+]?[0-9]+)?|NaN|\+INF|-INF",
    "duration": r"[-+]?P(\d+Y)?(\d+M)?(\d+D)?(T(\d+H)?(\d+M)?(\d+S)?)?",
    "integer": r"[+-]?\d+",
    "string": r"(.|\s)*",
    "time": rf"\d{{2}}:\d{{2}}:\d{{2}}(\.\d+)?{_ZONE}",
}
BOUNDS = ["minInclusive", "minExclusive", "maxInclusive", "maxExclusive"]
LENGTHS = ["length", "minLength", "maxLength"]
# XML Schema ignores white space around a length.
COUNT = r"[ \t\r\n]*[0-9]+[ \t\r\n]*"
LIMITS = {base: ["pattern", "enumeration", *BOUNDS] for base in LITERALS}
LIMITS["string"] = ["pattern", "enumeration", *LENGTHS]
LIMITS["boolean"] = ["pattern"]
# The limits whose value has a form that depends on the type.
WITH_TYPE = [f"{{{XS}}}{it}" for it in ["pattern", "enumeration", *BOUNDS, *LENGTHS]]
# Only the audit tool has these (`XsRestriction.g.cs`). It checks no more of an `xs:anyURI`
# than that it has no spaces, and the documentation says nothing about it.
LITERALS |= {"float": LITERALS["double"], "decimal": _NUMBER}
LIMITS |= {"float": LIMITS["double"], "decimal": LIMITS["double"]}
LIMITS["anyURI"] = LIMITS["string"]

# XML Schema does not allow two of these in the same restriction, e.g. in
# https://www.w3.org/TR/xmlschema-2/#minExclusive-coss.
CONFLICTS = [
    set(BOUNDS[:2]),
    set(BOUNDS[2:]),
    set(LENGTHS[:2]),
    {"length", "maxLength"},
]

# The lower and upper limits that must leave some value, e.g. by
# https://www.w3.org/TR/xmlschema-2/#minInclusive-less-than-equal-to-maxInclusive.
ORDERS = [(least, most) for least in BOUNDS[:2] for most in BOUNDS[2:]]
ORDERS += [("minLength", "maxLength")]

_TYPES = etree.XMLSchema(
    etree.fromstring(
        f'<xs:schema xmlns:xs="{XS}">'
        + "".join(f'<xs:element name="{it}" type="xs:{it}"/>' for it in LITERALS)
        + "</xs:schema>"
    )
)


@cache
def is_literal(base: str, text: str) -> bool:
    """Whether the text is a value of the type, by the documentation and XML Schema."""
    if base == "anyURI":
        return True
    node = etree.Element(base)
    # Only the documentation allows a plus sign before a duration or an infinite number.
    node.text = text.removeprefix("+")
    is_right = re.fullmatch(LITERALS[base], text, re.ASCII) is not None
    return is_right and _TYPES.validate(node)


def _restriction(base: str, **limits: str) -> etree._Element:
    """A schema with a restriction."""
    schema = etree.Element(f"{{{XS}}}schema", nsmap={"xs": XS})
    simple = etree.SubElement(schema, f"{{{XS}}}simpleType", name="limited")
    node = etree.SubElement(simple, f"{{{XS}}}restriction", base=f"xs:{base}")
    for name, value in limits.items():
        etree.SubElement(node, f"{{{XS}}}{name}", value=value)
    return schema


def _is_schema(schema: etree._Element) -> bool:
    """Whether libxml2 accepts the schema."""
    try:
        etree.XMLSchema(schema)
    except etree.XMLSchemaParseError:
        return False
    return True


@cache
def is_contradiction(
    base: str, least: str, low: str, most: str, high: str
) -> bool | None:
    """Whether a lower and an upper limit leave no value, although each of them is right.

    Returns `None` if libxml2 and xmlschema disagree, or if only one of the limits has a time
    zone. The order of these two is open, but neither program says so.
    """
    limits = (low, high)
    if least == "minLength":
        # libxml2 does not compare the lengths.
        is_right = all(re.fullmatch(COUNT, it) for it in limits)
        return is_right and int(low) > int(high)
    if not all(is_literal(base, it) for it in limits):
        return False
    if base in {"date", "dateTime", "time"}:
        zones = [re.search(r"(Z|[+-]\d{2}:\d{2})$", it) is None for it in limits]
        if zones[0] != zones[1]:
            return None
    # Only the documentation allows a plus sign here, see above.
    schema = _restriction(base, **{least: low.lstrip("+"), most: high.lstrip("+")})
    is_wrong = not _is_schema(schema)
    try:
        xmlschema.XMLSchema10(etree.tostring(schema).decode())
        is_other = False
    except xmlschema.XMLSchemaException:
        is_other = True
    return is_wrong if is_wrong == is_other else None


@cache
def is_pattern(text: str) -> bool | None:
    """Whether the text is a regular expression of XML Schema.

    Returns `None` if libxml2 and elementpath disagree.
    """
    is_right, is_other = _is_schema(_restriction("string", pattern=text)), True
    try:
        re.compile(translate_pattern(text, 0, "1.0", False, False, False))
    except (RegexError, re.error):
        is_other = False
    return is_right if is_right == is_other else None


def _name(node: etree._Element) -> str:
    return etree.QName(node).localname


def _is_wrong_name(text: str, *, is_class: bool) -> bool:
    """Whether a name is blank, or that of a class is not in upper case."""
    return not text.strip() or (
        is_class and (text != text.upper() or not text.startswith("IFC"))
    )


def _is_wrong_limit(node: etree._Element) -> bool:
    """Whether the value of a limit does not fit the type of the restriction."""
    text, kind = node.get("value"), _name(node)
    if text is None:
        return True
    if kind == "pattern":
        return not is_pattern(text)
    base = parent(node).get("base", "").removeprefix("xs:")
    for least, most in ORDERS:
        found = parent(node).find(f"{{{XS}}}{least}")
        low = None if found is None or kind != most else found.get("value")
        if low is not None and is_contradiction(base, least, low, most, text):
            return True
    if kind in LENGTHS:
        return re.fullmatch(COUNT, text) is None
    holder = parent(parent(node))
    if base == "string" and _name(holder) in NAMES:
        return _is_wrong_name(text, is_class=_name(parent(holder)) == "entity")
    return not is_literal(base, text)


def _is_wrong_restriction(node: etree._Element) -> bool:
    """Whether the type or the kinds of limits are wrong."""
    kinds = {_name(it) for it in node} - {"annotation"}
    prefix, _, base = node.get("base", "").partition(":")
    is_wrong = prefix != "xs" or not kinds or not kinds <= {*LIMITS.get(base, [])}
    is_name = _name(parent(node)) in NAMES
    return (
        is_wrong
        or (is_name and base != "string")
        or any(conflict <= kinds for conflict in CONFLICTS)
    )


def _is_wrong_facet(facet: etree._Element) -> bool:
    rows = ROWS.get(_name(facet), {}).get(facet.get("cardinality", "required"))
    parts = ["dataType"] if facet.get("dataType") is not None else []
    parts += ["value"] if facet.find(f"{{{IDS}}}value") is not None else []
    # The schema finds a cardinality that does not exist.
    if rows is not None and " ".join(parts) not in rows:
        return True
    names = facet.iter(f"{{{IDS}}}simpleValue")
    return (
        any(
            _is_wrong_name(
                it.text or "", is_class=_name(parent(parent(it))) == "entity"
            )
            for it in names
            if _name(parent(it)) in NAMES
        )
        or any(map(_is_wrong_restriction, facet.iter(RESTRICTION)))
        or any(map(_is_wrong_limit, facet.iter(*WITH_TYPE)))
    )


def _usage(specification: etree._Element) -> tuple[str, str]:
    node = specification.find("{*}applicability")
    assert node is not None
    return node.get("minOccurs", "1"), node.get("maxOccurs", "1")


def _is_wrong_specification(node: etree._Element) -> bool:
    usage = _usage(node)
    has_requirements = bool(find(node, "ids:requirements/*"))
    if (usage, has_requirements) in {(OPTIONAL, False), (PROHIBITED, True)}:
        return True
    is_empty = not find(node, "ids:applicability/*")
    return is_empty or usage not in {REQUIRED, OPTIONAL, PROHIBITED}


def _place(node: etree._Element) -> str:
    """The specification or facet that an element is in, as in the path of a notice."""
    names = []
    for it in [node, *node.iterancestors()]:
        above = next(it.iterancestors(), None)
        if _name(it) == "info":
            names.append("info")
        elif above is not None and _name(above) in LISTS:
            number = len([*it.itersiblings(preceding=True)])
            names.append(f"{_name(above)}[{number}]")
    return ".".join(reversed(names))


def place_of(path: str) -> str:
    """The specification or facet of a notice."""
    facet = r"(\.(applicability|requirements)\[\d+\])?"
    found = re.match(rf"info|specifications\[\d+\]{facet}", path)
    return found[0] if found else ""


def _limit_path(node: etree._Element) -> str:
    """The path that a notice about the value of a limit has."""
    kind = _name(node)
    before = [it for it in node.itersiblings(preceding=True) if it.tag == node.tag]
    number = len(before)
    limit = re.sub("[A-Z]", lambda it: f"_{it[0].lower()}", kind)
    limit = {
        "enumeration": f"enumerations[{number}].value",
        "pattern": f"patterns[{number}]",
    }.get(kind, limit)
    holder = parent(parent(node))
    field = FIELDS.get(_name(holder), _name(holder))
    above = "entity." if _name(parent(parent(holder))) == "partOf" else ""
    return f"{_place(node)}.{above}{field}.{limit}"


class Rules:
    """What is wrong in a file."""

    def __init__(self, xml: bytes, schema: Schema) -> None:
        root = etree.fromstring(xml)
        wrong = [node for path in schema.errors(xml) for node in find(root, path)]
        # The schema also allows years with more digits, which `DataTypes.md` does not.
        dates = find(root, "ids:info/ids:date")
        wrong += [it for it in dates if not is_literal("date", it.text or "")]
        specifications = find(root, "//ids:specification")
        wrong += filter(_is_wrong_specification, specifications)
        restrictions: list[etree._Element] = []
        for node in specifications:
            # All requirements of a prohibited specification are wrong, so what is in
            # them does not matter.
            is_prohibited = _usage(node) == PROHIBITED
            unwanted = find(node, "ids:requirements//*") if is_prohibited else []
            wrong = [it for it in wrong if it not in unwanted]
            facets = [it for it in find(node, "*/*") if it not in unwanted]
            wrong += filter(_is_wrong_facet, facets)
            # The schema only reports the first element that is too many.
            wrong += find(node, "ids:applicability/ids:entity[position() > 1]")
            restrictions += [it for facet in facets for it in facet.iter(RESTRICTION)]
        # The specifications and facets that break a rule.
        self.places = {_place(it) for it in wrong}
        # The values in the restrictions that are right otherwise: whether they are wrong.
        self.limits = {
            _limit_path(limit): _is_wrong_limit(limit)
            for it in restrictions
            if not _is_wrong_restriction(it)
            for limit in it.iter(*WITH_TYPE)
        }
