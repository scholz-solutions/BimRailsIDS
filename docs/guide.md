# User guide

The examples are in Python. The last section describes the [Rust API](#rust), which has the same
functions. The [documentation of the standard](ids/README.md) explains the terms.

- [Read, change and write a file](#read-change-and-write-a-file)
- [Find and edit values](#find-and-edit-values)
- [Write a specification](#write-a-specification)
- [Values and restrictions](#values-and-restrictions)
- [Usage of a specification](#usage-of-a-specification)
- [Cardinality of a requirement](#cardinality-of-a-requirement)
- [See what is missing or wrong](#see-what-is-missing-or-wrong)
- [Check values with a reviewer](#check-values-with-a-reviewer)
- [Look something up in a catalogue](#look-something-up-in-a-catalogue)
- [From a table and back](#from-a-table-and-back)
- [Merge, split and compare files](#merge-split-and-compare-files)
- [Fill in a template](#fill-in-a-template)
- [Check a file with the IDS-Audit-tool](#check-a-file-with-the-ids-audit-tool)
- [What gets lost](#what-gets-lost)
- [Errors](#errors)
- [Python details](#python-details)
- [Rust](#rust)

## Read, change and write a file

`Document.from_xml` turns the bytes of a file into a `Document`, and `to_xml` turns it back into
XML:

```python
from pathlib import Path

import bimrails_ids as ids

document = ids.Document.from_xml(Path("fire.ids").read_bytes())
info = document.info.__replace__(date="2026-12-31", milestone="Tender")
document = document.__replace__(info=info)
Path("copy.ids").write_bytes(document.to_xml())
```

`fire.ids` is the file from the [README](../README.md#usage). Any other IDS file works too, e.g. one of the
[examples of buildingSMART](https://github.com/buildingSMART/IDS/tree/development/Examples).

All objects are immutable. `__replace__` returns a copy with other values; from Python 3.13 on, you can
write `copy.replace(document, info=info)` instead. To add or remove a part of a list, pass the whole new
list. Only `Facet` and `Value` have no `__replace__`: create a new one.

Read the file as bytes, not as text: `from_xml` finds out the encoding. It accepts elements in a
wrong order. A damaged file raises an [`Error`](#errors). Values that
IDS does not allow stay in the document as they are, and [`notices`](#see-what-is-missing-or-wrong)
reports them.

Content that is not part of IDS is missing in the new file ([what gets lost](#what-gets-lost)). You can also write a
document that is still incomplete.

## Find and edit values

`find_all` returns all values of a class, wherever they are in the document:

```python
data_types = {prop.data_type for prop in ids.find_all(document, ids.Property)}
```

`edit` replaces them:

```python
def for_ifc4_too(specification: ids.Specification) -> ids.Specification:
    versions = specification.ifc_versions
    if "IFC4" in versions:
        return specification
    return specification.__replace__(ifc_versions=[*versions, "IFC4"])


document = ids.edit(document, ids.Specification, for_ifc4_too)
```

Both also take a part of a document. This example adds an instruction to the required fire ratings,
but not to those that select objects:

```python
def explain(prop: ids.Property) -> ids.Property:
    if prop.name != ids.Value.Simple("FireRating"):
        return prop
    return prop.__replace__(instructions="Use the classes of the fire safety concept.")


def explain_required(specification: ids.Specification) -> ids.Specification:
    required = [
        ids.edit(it, ids.Property, explain) for it in specification.requirements
    ]
    return specification.__replace__(requirements=required)


document = ids.edit(document, ids.Specification, explain_required)
```

A facet is one of six variants, and a value is one of two. Their content is in `value`: for a
`Value.Simple` the text, and for a `Value.Restriction` the [`Restriction`](#values-and-restrictions). The
content of a facet is easiest to get with `match`:

```python
for specification in document.specifications:
    for facet in specification.requirements:
        match facet:
            case ids.Facet.Property(prop):
                print(specification.name, prop.property_set, prop.name)
            case ids.Facet.Material(material):
                print(specification.name, material.value)
```

## Write a specification

A specification selects objects of the model (`applicability`) and says what each of them needs
(`requirements`). Both are lists of facets:

```python
load_bearing_walls = ids.Specification(
    name="Load-bearing walls",
    identifier="ARC-01",
    ifc_versions=["IFC4", "IFC4X3_ADD2"],
    description="The fire safety concept needs the fire rating.",
    instructions="The architect enters the values before the tender.",
    applicability=[
        ids.Entity(
            name=ids.Restriction(
                base="xs:string", enumerations=["IFCWALL", "IFCWALLSTANDARDCASE"]
            )
        ),
        ids.Property(
            property_set="Pset_WallCommon",
            name="LoadBearing",
            data_type="IFCBOOLEAN",
            value="true",
        ),
    ],
    requirements=[
        ids.Property(
            property_set="Pset_WallCommon", name="FireRating", data_type="IFCLABEL"
        ),
        ids.Material(),
        ids.PartOf(
            entity=ids.Entity(name="IFCBUILDINGSTOREY"),
            relation="IFCRELCONTAINEDINSPATIALSTRUCTURE",
        ),
    ],
)
document = ids.Document(
    info=ids.Info(title="Fire safety", author="office@example.com"),
    specifications=[load_bearing_walls],
)
```

An object is selected if it matches all facets of the applicability, and it has to meet all
requirements.

Where a `Facet` or a `Value` is expected, its content alone is enough: `ids.Entity(…)` stands for
`ids.Facet.Entity(ids.Entity(…))`, and `"IFCWALL"` for `ids.Value.Simple("IFCWALL")`. In the same way, a
text stands for an `Enumeration` without a documentation. When you read a field, you always get the
`Facet`, `Value` or `Enumeration`, so compare it with `ids.Value.Simple("IFCWALL")` and not with
`"IFCWALL"`.

The texts for `ifc_versions` are `IFC2X3`, `IFC4` and `IFC4X3_ADD2`. Write the names of classes and data
types in upper case. Subclasses do not count: name each class that you mean in a `Restriction`, as in the
example. A second `Entity` in the applicability is not allowed. [Structure](ids/structure.md#facets) describes all facets.

## Values and restrictions

A value is either a text or a `Restriction`, which allows several values:

```python
one_of = ids.Restriction(
    base="xs:string",
    enumerations=["REI 30", "REI 60", "REI 90"],
)
pattern = ids.Restriction(base="xs:string", patterns=["DT[0-9]{2}"])
bounds = ids.Restriction(base="xs:double", min_inclusive="0.2", max_exclusive="0.5")
length = ids.Restriction(base="xs:string", max_length="20")

thickness = ids.Property(
    property_set="Qto_WallBaseQuantities",
    name="Width",
    data_type="IFCLENGTHMEASURE",
    value=bounds,
)
```

| Field | A value has to |
| --- | --- |
| `enumerations` | be one of them |
| `patterns` | match one of them as a whole |
| `min_inclusive`, `max_inclusive` | be at least or at most this |
| `min_exclusive`, `max_exclusive` | be greater or smaller than this |
| `length`, `min_length`, `max_length` | have this number of characters |

If a restriction has several kinds of limits, a value has to meet all of them. `base` is the kind of the
values. It has to fit the data type of the property;
[DataTypes.md](https://github.com/buildingSMART/IDS/blob/development/Documentation/ImplementersDocumentation/DataTypes.md)
of buildingSMART has the table. For names, it is always `xs:string`.

All values are `str`, also numbers, exactly as in the file:

- A number has a decimal point and no thousands separator, e.g. `0.25` or `2.5e-1`. An integer has no
  decimal point.
- True and false are `true` and `false` in lower case.
- Measures are in the
  [SI unit of their data type](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/units.md),
  e.g. metres. A file cannot name another unit, so convert the values before.

`notices` checks how a value is written only in a restriction. For a single value such as `0,25`, use
[a reviewer](#check-values-with-a-reviewer) or the [IDS-Audit-tool](#check-a-file-with-the-ids-audit-tool).

A pattern is a regular expression of XML Schema. It always applies to the whole value, and it differs
from those of Python: it has no lookahead, no lazy quantifiers such as `.*?` and no groups such as
`(?:…)`. `^` and `$` are normal characters in it. `notices` does not report them, but `^DT01$` does not
match the name `DT01`.

## Usage of a specification

`usage` says whether the model has to contain objects that the applicability selects:

| `usage` | In the file | Meaning |
| --- | --- | --- |
| `required` (default) | `minOccurs="1" maxOccurs="unbounded"` | The model needs at least one such object. All of them have to meet the requirements. |
| `optional` | `minOccurs="0" maxOccurs="unbounded"` | The model may have no such object. All that it has have to meet the requirements, of which there has to be at least one. |
| `prohibited` | `minOccurs="0" maxOccurs="0"` | The model must not have such an object. There are no requirements. |

Use `optional` if a file is for several models, and not each of them contains such objects. This example
leaves all others as they are:

```python
def not_in_every_model(specification: ids.Specification) -> ids.Specification:
    if specification.usage != "required" or not specification.requirements:
        return specification
    return specification.__replace__(usage="optional")


document = ids.edit(document, ids.Specification, not_in_every_model)
```

The [example](../examples/family_house/README.md) uses `prohibited` to keep pipes and cables out of the architecture
model.

IDS allows no other numbers. If a file has some, `usage` contains both, e.g. `"1 1"`, and
`notices` reports it. That is also what you get if a file has neither attribute, because the
default of both is 1.

## Cardinality of a requirement

Each requirement except an `Entity` has a `cardinality`. Without one, it is `required`. For an
attribute, a classification and a material, it means:

| `cardinality` | Without a `value` | With a `value` |
| --- | --- | --- |
| `required` | The object must have it. | It must have this value. |
| `optional` | not allowed | The object may lack it. If it has it, it must have this value. |
| `prohibited` | The object must not have it. | It must not have this value. It may lack it. |

The other facets differ:

- **Property:** `optional` needs a `data_type`, and a `value` is not necessary. `prohibited` allows
  neither of them.
- **PartOf:** `optional` is not allowed.
- **Entity:** it is always required.

```python
no_asbestos = ids.Material(value="asbestos", cardinality="prohibited")
```

This table and that of the [usage](#usage-of-a-specification) follow the
[user manual](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/specifications.md#cardinality)
of buildingSMART and its pages about the facets.

## See what is missing or wrong

```python
for notice in document.notices():
    print(notice)  # e.g. "info.title: missing"
```

`notices` checks the document against the rules of IDS, those of the schema and those in its
documentation. It works on the document, not on the XML, and changes nothing. A `Notice` has these attributes:

| Attribute | Content |
| --- | --- |
| `path` | the field, e.g. `specifications[0].requirements[1].data_type`; indices start at 0 |
| `kind` | see below |
| `text` | what is wrong, e.g. `must be a date such as 2026-12-31` |

| Kind | Meaning |
| --- | --- |
| `missing` | IDS requires the field. |
| `malformed` | The value is not written as it has to be, e.g. a date as `31.12.2026`. |
| `not allowed` | IDS does not allow the value here, or it contradicts another one, e.g. a minimum above the maximum. |
| `repeated` | Two specifications have the same identifier. The file is valid, but programs may confuse them. |
| `objection` | [A reviewer](#check-values-with-a-reviewer) that you have passed to `notices` objects to the value. |

If there are no notices or only those of the kinds `repeated` and `objection`, the file is valid by the schema.
This does not mean that a specification makes sense for IFC. On its own, `notices` does not check whether a
class, property or data type exists, or whether a value fits its data type.
[Rules outside of the schema](ids/structure.md#rules-outside-of-the-schema) lists what `notices`
checks and what it does not.

## Check values with a reviewer

`notices` only knows the rules of IDS. A `Reviewer` adds other knowledge, e.g. the content of IFC or the names
that a company has agreed on. It is an object with one method, which returns what speaks against a text, or
`None` if the text is right or the reviewer does not know. This one uses the tables of
[IfcOpenShell](https://docs.ifcopenshell.org), which you can install with `pip install ifcopenshell`:

```python
from functools import cache

import ifcopenshell.util.pset


@cache
def standard_sets(version: str) -> dict[str, set[str]]:
    """The property sets of a version of IFC, each with the names of its properties."""
    if version not in {"IFC2X3", "IFC4", "IFC4X3_ADD2"}:
        return {}  # A file can contain any text here.
    template = ifcopenshell.util.pset.get_template(version.removesuffix("_ADD2"))
    return {
        it.Name: {prop.Name for prop in it.HasPropertyTemplates or ()}
        for file in template.templates
        for it in file.by_type("IfcPropertySetTemplate")
    }


class IfcReviewer:
    def objection(
        self, text: str, field: str, facet: ids.Facet, specification: ids.Specification
    ) -> str | None:
        if not isinstance(facet, ids.Facet.Property):
            return None
        prop = facet.value
        if field == "value" and prop.data_type == "IFCBOOLEAN":
            is_right = text in {"true", "false", "0", "1"}
            return None if is_right else "must be `true` or `false`"
        if field == "name" and isinstance(prop.property_set, ids.Value.Simple):
            name = prop.property_set.value
            for version in specification.ifc_versions:
                properties = standard_sets(version).get(name)
                if properties and text not in properties:
                    return f"`{name}` of {version} has no property `{text}`"
        return None


for notice in document.notices(IfcReviewer()):
    print(notice)
```

The library asks about each text in a facet, except for fields that IDS does not allow there:

| Argument | Content |
| --- | --- |
| `text` | a single value, one of the `enumerations` of a restriction, or any other text of the facet, also `data_type`, `cardinality`, `uri` and `instructions` |
| `field` | the field of the facet, e.g. `property_set`, or `entity.name` in a `PartOf`; for the other fields of a restriction with their names, e.g. `value.base` |
| `facet` | the facet with the text |
| `specification` | the specification with the facet, for the versions of IFC and the class |

An objection becomes a notice of the kind `objection`. Look at `field` first, and return `None` for all fields
that the reviewer does not check. Also return `None` for names that it does not know: a company can define its own
property sets, for example.

`notices` asks one question after another and waits for each answer. If the data comes from a service on the
internet, load it before, or keep what the service has answered. If the reviewer raises an exception, so does
`notices`.

## Look something up in a catalogue

A program for writing IDS files should offer people what they can choose from, instead of an empty text field. A
`Catalogue` provides this, e.g. from a dictionary of the
[bSDD](https://github.com/buildingSMART/bSDD/blob/master/Documentation/bSDD%20API.md), the content of IFC or the
standards of a company. The library defines only the two methods, so that every program can work with every
catalogue. It contains no catalogue and never calls one.

| Method | Returns |
| --- | --- |
| `search(text)` | the entries that fit what a person has typed, the best ones first |
| `details(entry)` | the entry with all that is known about it |

If the catalogue cannot be read, e.g. without a connection, they raise an exception, and the program has to
handle it.

A `CatalogueEntry` contains what a person has to know, and the `facet` for the document. This catalogue has the
walls of a company:

```python
from collections.abc import Sequence


class Walls:
    ROWS = {"W-10": "Fire wall", "W-20": "Shear wall"}

    def search(self, text: str) -> Sequence[ids.CatalogueEntry]:
        return [
            ids.CatalogueEntry(
                name=name,
                facet=ids.Classification(system="Example Ltd", value=code),
                ifc_classes=["IFCWALL"],
            )
            for code, name in self.ROWS.items()
            if text.lower() in name.lower()
        ]

    def details(self, entry: ids.CatalogueEntry) -> ids.CatalogueEntry:
        rating = ids.Property(
            property_set="Pset_WallCommon", name="FireRating", data_type="IFCLABEL"
        )
        rating_entry = ids.CatalogueEntry(name="Fire rating", facet=rating)
        return entry.__replace__(requirements=[rating_entry])


catalogue: ids.Catalogue = Walls()
found = catalogue.search("fire")  # what a person has typed
entry = catalogue.details(found[0])  # what the person has chosen
specification = ids.Specification(
    name=entry.name,
    ifc_versions=["IFC4"],
    applicability=[entry.facet],
    requirements=[it.facet for it in entry.requirements],
)
```

`ifc_classes` helps a program to offer only what fits the class of a specification, or to add an `Entity` to the
applicability.

The applicability does not allow a `uri`: use `entry.facet.value.__replace__(uri=None)` there.

## From a table and back

Requirements are often collected in a table, here in `requirements.csv`:

```csv
name,identifier,class,set,property,type,value
Fire rating of walls,ARC-01,IFCWALL,Pset_WallCommon,FireRating,IFCLABEL,REI 90
```

This example makes one specification of each row. An empty cell is an empty text and not a missing value, hence the
`or None`. The encoding `utf-8-sig` also reads the files of Excel. In some countries, Excel
separates the cells by `;`, so pass `delimiter=";"` to `DictReader` there:

```python
import csv

with open("requirements.csv", newline="", encoding="utf-8-sig") as file:
    rows = list(csv.DictReader(file))
from_table = ids.Document(
    info=ids.Info(title="Requirements from the table"),
    specifications=[
        ids.Specification(
            name=row["name"],
            identifier=row["identifier"] or None,
            ifc_versions=["IFC4"],
            applicability=[ids.Entity(name=row["class"])],
            requirements=[
                ids.Property(
                    property_set=row["set"],
                    name=row["property"],
                    data_type=row["type"] or None,
                    value=row["value"] or None,
                )
            ],
        )
        for row in rows
    ],
)
```

If a program returns numbers instead of texts, convert them, e.g. with `str`.

For the way back, a value needs a readable text. This example lists the allowed values and shows other
limits as they are in Python:

```python
def text(value: ids.Value | None) -> str:
    match value:
        case ids.Value.Simple(simple):
            return simple
        case ids.Value.Restriction(limits) if limits.enumerations:
            return " or ".join(it.value or "" for it in limits.enumerations)
        case ids.Value.Restriction(limits):
            return repr(limits)
    return ""


for specification in document.specifications:
    for facet in specification.requirements:
        for prop in ids.find_all(facet, ids.Property):
            cells = (prop.property_set, prop.name, prop.value)
            print(specification.name, *map(text, cells), sep=";")
```

## Merge, split and compare files

Each specification is checked on its own, so you can put those of several files into one document:

```python
documents = [
    ids.Document.from_xml(Path(name).read_bytes())
    for name in ("architecture.ids", "structure.ids")
]
merged = ids.Document(
    info=ids.Info(title="All requirements"),
    specifications=[it for document in documents for it in document.specifications],
)
repeated = [it for it in merged.notices() if it.kind == "repeated"]
```

The information about the files is not merged: `milestone` and `purpose`
apply to a whole file, so check that they still fit.

An identifier can occur in several files. `notices` then reports it as `repeated`, and you
decide whether it is the same specification or needs another identifier. Do not simply number all of them
again, because other documents may refer to them.

The other way round, this example writes one file for each discipline, if the identifiers start with it, e.g. `ARC-01`:

```python
parts: dict[str, list[ids.Specification]] = {}
for specification in merged.specifications:
    discipline = (specification.identifier or "other").partition("-")[0]
    parts.setdefault(discipline, []).append(specification)
for discipline, specifications in parts.items():
    info = merged.info.__replace__(title=f"Requirements {discipline}")
    part = ids.Document(info=info, specifications=specifications)
    Path(f"{discipline}.ids").write_bytes(part.to_xml())
```

In the same way, you can write one file for each phase with another `milestone`.

Objects with the same content are equal. If every specification has its own identifier, this finds what has changed
between two versions of a file:

```python
def by_identifier(path: str) -> dict[str | None, ids.Specification]:
    document = ids.Document.from_xml(Path(path).read_bytes())
    return {it.identifier: it for it in document.specifications}


old, new = by_identifier("old.ids"), by_identifier("new.ids")
added = new.keys() - old.keys()
removed = old.keys() - new.keys()
changed = [it for it in old.keys() & new.keys() if old[it] != new[it]]
```

`to_xml` always writes the same document in the same form, so a comparison of the lines of two files, e.g. with Git,
also shows only real changes.

## Fill in a template

A template can contain placeholders, e.g. for the name of the project. `edit` replaces them in all values:

```python
def fill_in(value: ids.Value) -> ids.Value:
    match value:
        case ids.Value.Simple(text):
            return ids.Value.Simple(text.replace("{{project}}", "Office Berlin"))
    return value


filled = ids.edit(document, ids.Value, fill_in)
```

A translation works the same way, with `edit` on `ids.Specification` for `name`, `description` and `instructions`, and on
each class of a facet for its `instructions`.

## Check a file with the IDS-Audit-tool

The [IDS-Audit-tool](https://github.com/buildingSMART/IDS-Audit-tool) of buildingSMART knows the IFC schemas
and finds what [`notices`](#see-what-is-missing-or-wrong) alone cannot. Run it before you send a file to
anyone. It needs the .NET SDK:

```bash
dotnet tool install --global ids-tool.CommandLine
ids-tool audit fire.ids
```

An exit code of 0 means that the tool found no errors. The
[developer guide](https://github.com/buildingSMART/IDS/blob/development/Documentation/ImplementersDocumentation/developer-guide.md)
of IDS also names a [website](https://www.xbim.it/ids) that runs the tool in the browser.

The tool does not replace `notices` either. It accepts, for example, patterns that are no regular
expressions of XML Schema ([why](architecture.md#patterns)).

## What gets lost

A file that is read and written again contains the same data, except for:

- **Content that is not part of IDS**, e.g. elements of a vendor and `xs:totalDigits`.
- **Some of the explanations in a restriction:** those of a pattern or another limit, a second one in the same place,
  and markup, but not its words. Those of the restriction and of its `enumerations` are kept.
- **Empty elements and attributes** where IDS needs a content, e.g. `<ids:value/>`. They count as missing.
- **Repeated elements** that may occur only once. The first one counts.
- **Comments, processing instructions and a `DOCTYPE`.**
- **Elements that only a draft of IDS has.** The library reads a file that names no version as 1.0. If it is a
  draft, check it before you use it: `notices` reports only some of the differences.

`notices` does not report what was lost, because it checks the document and not the file. Characters that XML does
not allow are kept: `notices` reports them, and `to_xml` fails until you remove them.

The form of the file can change without a change of the data:

- The prefixes are always `ids:`, `xs:` and `xsi:`, and the encoding is UTF-8.
- The facets of an applicability are in the order of the schema. Those of the requirements keep
  their order.
- `minOccurs` and `maxOccurs` are always written, also if the file left out one of them.
- The address of the schema is always the official one.

## Errors

`from_xml` and `to_xml` raise an `ids.Error`, which is a `ValueError`. Its text names the field that cannot be
written, or the XML and, if it is known, the line:

```python
try:
    ids.Document.from_xml(b"<ids/>")
except ids.Error as error:
    print(error)
```

`from_xml` fails if

- the file is truncated, is not correct XML or is nested too deeply
- its encoding is unknown or wrong
- the root element is not `ids` in the namespace of IDS
- it names another version of IDS than 1.0 ([versions](ids/README.md#versions))

`to_xml` fails only if XML cannot represent the content: for most control characters, an IFC version that is
not one word, and a `usage` that is neither one of the three texts nor two words.

A value of a wrong type, such as `data_type=5`, is a `TypeError`.

## Python details

### Types

Lists are `tuple`, and parameters take any sequence. The texts of a list, such as `cardinality`, are `str`, and the
documentation of the field names those that IDS has. Others are accepted too, because a file may contain them.

Documents, their parts and notices can be pickled, for example to send them to another process.

### Performance

Reading a field copies its value. In a loop, store large values such as `document.specifications` in a
variable.

`from_xml`, `to_xml` and `notices` release the GIL, so other threads can run in the meantime. `edit`,
`find_all`, `__replace__` and `notices` with a reviewer do not. In `asyncio`, use a thread to avoid blocking
the event loop:

```python
import asyncio


async def read(data: bytes) -> ids.Document:
    return await asyncio.to_thread(ids.Document.from_xml, data)
```

## Rust

The names are the same as in Python, and the types of the model are in the module `model`:

| Rust | Python |
| --- | --- |
| struct | immutable class; the constructor takes keyword arguments |
| enum with content: `Facet`, `Value` | one class per variant, e.g. `Facet.Entity`, with the content in `value` |
| value list, e.g. `Cardinality` | `str` with the text of the file, e.g. `"required"` |
| `NoticeKind` | `str` with the name, e.g. `"not allowed"` |
| `String` | `str` |
| `Vec` | `tuple`; parameters take any sequence |
| `Error` | `ids.Error`, a `ValueError` |
| trait `Catalogue`, `Reviewer` | `typing.Protocol`; a class needs only the methods and no base class |

Documents are mutable:

```rust
use std::error::Error;
use std::fs;

use bimrails_ids::model::{IfcVersion, Property, Specification};
use bimrails_ids::{Document, find_all};

fn main() -> Result<(), Box<dyn Error>> {
    let mut document = Document::from_xml(fs::read("fire.ids")?)?;
    document.edit(|specification: &mut Specification| {
        if !specification.ifc_versions.contains(&IfcVersion::Ifc4) {
            specification.ifc_versions.push(IfcVersion::Ifc4);
        }
    });
    for specification in &document.specifications {
        let properties = find_all::<Property>(specification);
        println!("{} properties", properties.len());
    }
    for notice in document.notices() {
        println!("{notice}");
    }
    fs::write("copy.ids", document.to_xml()?)?;
    Ok(())
}
```

`edit` and `find_all` exist as methods of `Document` and as free functions, which also work on a part of a
document. Where Python takes the content of a `Facet`, Rust needs the variant, e.g.
`Facet::Entity(entity)`. A `&str` or a `Restriction` becomes a `Value` with `into()`.

`Document::notices_with` takes a `Reviewer`. It and the methods of both traits return a `Result`, where Python
raises exceptions.

The [documentation of the crate](../crates/bimrails-ids/src/lib.rs) contains an example that writes a
specification. For the full Rust documentation, run `cargo doc --open -p bimrails-ids` in the
repository.
