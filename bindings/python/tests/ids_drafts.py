"""Hypothesis strategy for documents that a user makes from the classes of the library.

Some of them follow all rules. The others break rules of one kind.
"""

from typing import Any, TypeVar

from bimrails_ids import (
    Attribute,
    Classification,
    Document,
    Entity,
    Enumeration,
    Facet,
    Info,
    Material,
    PartOf,
    Property,
    Restriction,
    Specification,
    edit,
)
from hypothesis import strategies as st
from ids_documents import TEXT
from ids_rules import CONFLICTS, LENGTHS, LIMITS, ROWS, is_literal, is_pattern
from ids_schemas import Version

T = TypeVar("T")

# The facets in the order of the schema.
FACETS = {
    "entity": Facet.Entity,
    "partOf": Facet.PartOf,
    "classification": Facet.Classification,
    "attribute": Facet.Attribute,
    "property": Facet.Property,
    "material": Facet.Material,
}
CLASSES = ["IFCWALL", "IFCDOOR", "IFCSPACE"]
RELATIONS = ["IFCRELAGGREGATES", "IFCRELNESTS", "IFCRELVOIDSELEMENT IFCRELFILLSELEMENT"]
URIS = [None, "", "https://a.example/1.0/class/A%20b", "urn:ä b"]


def _joined(*parts: list[str]) -> st.SearchStrategy[str]:
    """One text of each list, one after another."""
    return st.tuples(*map(st.sampled_from, parts)).map("".join)


# The parts of the values of each type, around the limits of what is right.
SIGN = ["", "+", "-"]
YEARS = ["2026", "2024", "1900", "2000", "0001", "0000", "26"]
MONTHS = ["01", "02", "12", "13"]
DAYS = ["01", "28", "29", "30", "31", "00", "32"]
HOURS = ["00", "09", "23", "24", "9"]
SIXTY = [":00", ":30", ":59", ":60", ""]
FRACTIONS = ["", "", ".0", ".5", "."]
ZONES = ["", "", "Z", "+01:00", "-14:00", "+14:30", "+13:59", "-05:60", "+1:00"]
DIGITS = ["", "0", "12"]
NUMBER = [SIGN, DIGITS, ["", ".", ","], DIGITS]
DATE = [YEARS, ["-"], MONTHS, ["-"], DAYS]
TIME = [HOURS, SIXTY, SIXTY, FRACTIONS]
FLOAT = _joined(*NUMBER, ["", "", "e", "E"], SIGN, DIGITS)
FLOAT |= _joined(SIGN, ["NaN", "INF", "nan"])
LITERALS = {
    "string": st.just(" ") | TEXT,
    "double": FLOAT,
    "integer": _joined(SIGN, DIGITS, ["", "", "."]),
    "date": _joined(*DATE, ZONES),
    "dateTime": _joined(*DATE, ["T", "T", "T", " "], *TIME, ZONES),
    "time": _joined(*TIME, ZONES),
    "duration": _joined(
        *[SIGN, ["P", "P", ""], ["", "6M", "1Y6M"], ["", "3D"]],
        *[["", "T"], ["", "5M", "4H5M"], ["", "6S", "6.5S"]],
    ),
    "decimal": _joined(*NUMBER, ["", "", "E1"]),
    "float": FLOAT,
    "anyURI": TEXT,
    "boolean": st.sampled_from(["true", "False", "2"]),
}
# A right value of each type, for documents without errors.
RIGHT = {
    "date": "2026-12-31",
    "dateTime": "2026-12-31T09:30:00",
    "time": "09:30:00",
    "duration": "P1Y6M",
    "boolean": "true",
}
# Parts of regular expressions. libxml2 does not know the escapes that are missing here.
PARTS = [*"ab09|()?*+{}[]^-.,$/ &é", r"\d", r"\p{L}", r"\P{Nd}", r"\p{IsBasicLatin}"]
PARTS += [r"\i", r"\c", r"\W", r"\n", r"\.", r"\-", r"\\", r"\/", r"\1", r"\b", r"\a"]
PARTS += [
    r"\p{Foo}",
    "{2}",
    "{2,}",
    "{2,5}",
    "{5,2}",
    "{,3}",
    "{2",
    "[a-z]",
    "[^a]",
    "[z-a]",
]
PARTS += ["[a-z-[aeiou]]", "[-a]", "[a-]", "(a|b)", "(?:a)", "(?=a)", "+?"]
PATTERNS = st.lists(st.sampled_from(PARTS), max_size=5).map("".join)
# In what a document can be wrong. Only one kind of error in each document makes sure that
# no error hides another one.
FLAWS = ["choice", "choice", "combination", "combination", "limits", "limits", "base"]
FLAWS += ["literal", "literal", "literal", "", "", ""]
ONE_TO_THREE = st.integers(1, 3)
# The fields of a restriction have the names of XML Schema in another form.
FIELDS = {
    "minInclusive": "min_inclusive",
    "minExclusive": "min_exclusive",
    "maxInclusive": "max_inclusive",
    "maxExclusive": "max_exclusive",
    "length": "length",
    "minLength": "min_length",
    "maxLength": "max_length",
}


class _Drafts:
    """Draws one document. The entry point is `document`."""

    def __init__(self, draw: st.DrawFn) -> None:
        self.draw = draw
        self.flaw = draw(st.sampled_from(FLAWS))

    def one(self, right: list[T], *wrong: Any) -> Any:
        """One of the values: a right one, or sometimes a wrong one."""
        if self.flaw == "choice" and self.draw(st.integers(0, 3)) == 0:
            return self.draw(st.sampled_from(wrong))
        return self.draw(st.sampled_from(right))

    def text(self) -> str | None:
        return self.draw(st.none() | TEXT)

    def many(self, least: int, most: int) -> range:
        return range(self.draw(st.integers(least, most)))

    def document(self, version: Version) -> Document:
        info = Info(
            title=self.one([self.draw(TEXT)], None),
            author=self.one([None, "a@b.de", "A b <c@d@e. f>"], "a", "@b.de", "a@.de"),
            date=self.draw(st.sampled_from([None, self.literal("date")])),
            milestone=self.text(),
        )
        count = self.one([1, 2, 3], 0)
        specifications = [self.specification() for _ in range(count)]
        return Document(version=version, info=info, specifications=specifications)

    def specification(self) -> Specification:
        usage = self.one(["required", "optional", "prohibited"], "1 1", "0 5", "a b")
        least, most = {"optional": (1, 5), "prohibited": (0, 0)}.get(usage, (0, 5))
        count = self.one([*range(least, most + 1)], 0, 1)
        versions = ["IFC2X3", "IFC4", "IFC4X3_ADD2"]
        fields = {
            "name": self.one([self.draw(TEXT)], None),
            "ifc_versions": self.one([versions[:1], versions[1:]], [], ["IFC2x3"]),
            "identifier": self.draw(st.sampled_from([None, "A", "B", "C"])),
            "instructions": self.text(),
            "requirements_description": self.text(),
        }
        applicability = [self.facet(it, is_required=False) for it in self.kinds()]
        kinds = [self.draw(st.sampled_from([*FACETS])) for _ in range(count)]
        requirements = [self.facet(it, is_required=True) for it in kinds]
        return Specification(
            usage=usage,
            applicability=applicability,
            requirements=requirements,
            **fields,
        )

    def kinds(self) -> list[str]:
        """The kinds of the facets that select the objects."""
        kinds = [self.draw(st.sampled_from([*FACETS])) for _ in self.many(1, 3)]
        if "entity" in kinds:
            kinds = ["entity", *(it for it in kinds if it != "entity")]
        # libxml2 does not check what follows an element that is too many.
        kinds = self.one([kinds], [], ["entity", "entity"])
        return self.draw(st.permutations(kinds))

    def facet(self, kind: str, *, is_required: bool) -> Facet:
        """A facet of the requirements, or one that selects objects."""
        fields: dict[str, Any] = {"instructions": self.text()} if is_required else {}
        if kind == "entity":
            fields = fields or self.one([{}], {"instructions": "a"})
            return Facet.Entity(self.entity().__replace__(**fields))
        rows = ROWS[kind]
        if is_required:
            choices = ROWS["property"] if self.flaw == "combination" else rows
            fields["cardinality"] = self.one([None, *choices], "optional", "no")
        else:
            fields = self.one([{}], {"instructions": "a"}, {"cardinality": "required"})
        parts = rows.get(fields.get("cardinality") or "required", [""])
        if self.flaw == "combination":
            parts = ["", "dataType", "value", "dataType value"]
        elif self.flaw in {"literal", "limits"}:
            parts = parts[-1:]
        parts = self.draw(st.sampled_from(parts))
        if kind not in {"partOf", "attribute"}:
            # The library does not check whether it is an address.
            fields["uri"] = self.one(URIS if is_required else [None], URIS[-1])
        if "dataType" in parts and kind == "property":
            fields["data_type"] = self.one(["IFCLABEL", "IFCREAL"], "IfcLabel", "")
        if "value" in parts and kind != "partOf":
            fields["value"] = self.value()
        return FACETS[kind](self.content(kind, fields))

    def content(self, kind: str, fields: dict[str, Any]) -> Any:
        match kind:
            case "partOf":
                relation = self.one([None, *RELATIONS], RELATIONS[-1].split()[0])
                return PartOf(entity=self.entity(), relation=relation, **fields)
            case "classification":
                return Classification(system=self.name(), **fields)
            case "attribute":
                return Attribute(name=self.name(), **fields)
            case "property":
                return Property(property_set=self.name(), name=self.name(), **fields)
        return Material(**fields)

    def entity(self) -> Entity:
        name = self.one(CLASSES, None, "", "IfcWall", "WALL")
        if self.draw(st.booleans()):
            name = self.restriction("string", *CLASSES, "IfcWall")
        predefined = self.draw(st.sampled_from([None, "", "SHEAR"]))
        return Entity(name=name, predefined_type=predefined)

    def name(self) -> str | Restriction | None:
        if self.flaw != "literal" and self.draw(st.booleans()):
            return self.restriction("string", "W 1", "ä", " ")
        return self.one(["Pset_WallCommon", "ä"], None, "", " ")

    def value(self) -> str | Restriction:
        if self.flaw not in {"literal", "limits"} and self.draw(st.booleans()):
            return self.draw(TEXT)
        # These are the types with different kinds of limits.
        bases = ["string", "double", "boolean"] if self.flaw == "limits" else [*LIMITS]
        return self.restriction(self.draw(st.sampled_from(bases)))

    def restriction(self, base: str, *names: str) -> Restriction:
        """A restriction of a value, or of a name to some that are possible.

        The last one of the names is wrong.
        """
        if self.flaw == "base":
            base = self.draw(st.sampled_from([*LIMITS]))
        limits = self.limits(base)
        fields = {
            name: self.literal(base) for kind, name in FIELDS.items() if kind in limits
        }
        for kind in LENGTHS:
            if kind in limits:
                fields[FIELDS[kind]] = self.one(["0", "12"], "-1", "", "a")
        most = 9 if self.flaw == "literal" else 2
        enumerations = []
        for _ in self.many(1, most) if "enumeration" in limits else []:
            value = self.literal(base)
            if names and base == "string":
                value = self.one([*names[:-1]], None, names[-1])
            enumerations.append(Enumeration(value=value, documentation=self.text()))
        patterns = self.many(1, most) if "pattern" in limits else []
        return Restriction(
            base=self.one([f"xs:{base}"], None, base, "xs:token"),
            documentation=self.text(),
            enumerations=enumerations,
            patterns=[self.pattern() for _ in patterns],
            **fields,
        )

    def limits(self, base: str) -> list[str]:
        """The kinds of limits in a restriction."""
        chosen = self.draw(st.permutations(LIMITS[base]))
        # The more values there are, the more of them can be wrong.
        chosen = chosen[: None if self.flaw == "literal" else self.draw(ONE_TO_THREE)]
        for conflict in CONFLICTS:
            if conflict <= {*chosen}:
                chosen.remove(min(conflict))
        if self.flaw == "limits":
            chosen = self.draw(st.sampled_from([[], chosen, chosen, chosen]))
            other = self.draw(st.sampled_from([*FIELDS, "enumeration", "pattern"]))
            chosen = [*{*chosen, other}] if chosen else []
        return chosen

    def literal(self, base: str) -> str:
        text = self.draw(LITERALS[base])
        if self.flaw == "literal" or is_literal(base, text):
            return text
        return RIGHT.get(base, "12")

    def pattern(self) -> str:
        text = self.draw(PATTERNS)
        is_right = is_pattern(text)
        # Two programs have to agree that it is wrong.
        is_wanted = is_right or (self.flaw == "literal" and is_right is False)
        return text if is_wanted else "DT[0-9]{2}"


@st.composite
def drafts(draw: st.DrawFn, version: Version) -> Document:
    """Documents that are complete or nearly so."""
    return _Drafts(draw).document(version)


def in_order(document: Document) -> Document:
    """The document with the facets that select the objects in the order of the schema."""

    def change(specification: Specification) -> Specification:
        facets = specification.applicability
        kinds = [*FACETS.values()]
        ordered = [it for kind in kinds for it in facets if isinstance(it, kind)]
        return specification.__replace__(applicability=ordered)

    return edit(document, Specification, change)
