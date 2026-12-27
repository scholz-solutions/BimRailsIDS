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
- [From a table and back](#from-a-table-and-back)
- [Merge files](#merge-files)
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

document = ids.Document.from_xml(Path("requirements.ids").read_bytes())  # any IDS file
info = document.info.__replace__(date="2026-12-31", milestone="Tender")
document = document.__replace__(info=info)
Path("copy.ids").write_bytes(document.to_xml())
```

All objects are immutable. `__replace__` returns a copy with other values; from Python 3.13 on, you can
write `copy.replace(document, info=info)` instead. To add or remove a part of a list, pass the whole new
list. Only `Facet`, `Value` and `Notice` have no `__replace__`: create a new one.

Read the file as bytes, not as text: `from_xml` finds out the encoding. It accepts small errors in the
XML, such as control characters or a `&` that is not escaped, and elements in a wrong order. If an error
leaves the content unclear, it raises an [`Error`](#errors). Values
that IDS does not allow stay in the document as they are, and
[`notices`](#see-what-is-missing-or-wrong) reports them.

Elements and attributes that are not part of IDS, such as those of a vendor, are dropped on reading and
therefore missing when you write the document. [What gets lost](#what-gets-lost) has the details.

You can write a document that is still incomplete and read it again later.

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

`notices` checks how a value is written only in a restriction. For a single value such as `0,25`, use the
[IDS-Audit-tool](#check-a-file-with-the-ids-audit-tool).

A pattern is a regular expression of XML Schema. It always applies to the whole value, and it differs
from those of Python: it has no lookahead, no lazy quantifiers such as `.*?` and no groups such as
`(?:…)`. `^` and `$` are normal characters in it. `notices` does not report them, but `^DT01$` does not
match the name `DT01`.

## Usage of a specification

`usage` says whether the model has to contain objects that the applicability selects:

| `usage` | In the file | Meaning |
| --- | --- | --- |
| `required` (default) | `minOccurs="1" maxOccurs="unbounded"` | The model needs at least one such object. All of them have to meet the requirements. |
| `optional` | `minOccurs="0" maxOccurs="unbounded"` | The model may have no such object. All that it has have to meet the requirements. |
| `prohibited` | `minOccurs="0" maxOccurs="0"` | The model must not have such an object. There are no requirements. |

Use `optional` if a file is for several models, and not each of them contains such objects. This example
leaves the prohibited specifications as they are:

```python
def not_in_every_model(specification: ids.Specification) -> ids.Specification:
    if specification.usage != "required":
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

If there are no notices or only those of the kind `repeated`, the file is valid by the schema. This does
not mean that a specification makes sense for IFC. The library does not know whether a class, property or data
type exists, or whether a value fits its data type.
[Rules outside of the schema](ids/structure.md#rules-outside-of-the-schema) lists what `notices`
checks and what it does not.

## From a table and back

Requirements are often collected in a table. This example makes one specification of each row. An empty cell
is an empty text and not a missing value, hence the `or None`:

```python
import csv

with open("requirements.csv", newline="", encoding="utf-8") as file:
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
                    data_type=row["type"],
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

## Merge files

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

## Check a file with the IDS-Audit-tool

The [IDS-Audit-tool](https://github.com/buildingSMART/IDS-Audit-tool) of buildingSMART knows the IFC schemas
and finds what [`notices`](#see-what-is-missing-or-wrong) cannot. Run it before you send a file to
anyone. It needs the .NET SDK:

```bash
dotnet tool install --global ids-tool.CommandLine
ids-tool audit requirements.ids
```

In our runs, the exit code was 0 for a file without errors. The
[developer guide](https://github.com/buildingSMART/IDS/blob/development/Documentation/ImplementersDocumentation/developer-guide.md)
of IDS also names a [website](https://www.xbim.it/ids) that runs the tool in the browser.

The tool does not replace `notices` either. It accepts, for example, patterns that are no regular
expressions of XML Schema ([why](architecture.md#patterns)).

Neither of them checks an IFC model. [IfcTester](https://docs.ifcopenshell.org/ifctester.html) does this.

## What gets lost

A file that is read and written again contains the same data, except for:

- **Content that is not part of IDS**, e.g. elements of a vendor, `xs:totalDigits`, and markup inside of an
  `xs:documentation`.
- **Repeated elements** that may occur only once. The first one counts.
- **Comments, processing instructions and a `DOCTYPE`.**
- **Characters that XML does not allow.**
- **Elements that only a draft of IDS has.** The library reads a file that names no version as 1.0. If it is a
  draft, `notices` reports the values that are not where 1.0 has them as missing.

`notices` does not report what was lost, because it checks the document and not the file.

The form of the file can change without a change of the data:

- The prefixes are always `ids:`, `xs:` and `xsi:`, and the encoding is UTF-8.
- The facets of an applicability are in the order of the schema. Those of the requirements keep
  their order.
- `minOccurs` and `maxOccurs` are always written, also if the file left out one of them.
- The address of the schema is always the official one.

## Errors

`from_xml` and `to_xml` raise an `ids.Error`, which is a `ValueError`. Its text names the field that cannot be
written, or the line if the XML is damaged:

```python
try:
    ids.Document.from_xml(b"<ids/>")
except ids.Error as error:
    print(error)
```

`from_xml` fails if

- the file is truncated, is not XML or is nested too deeply
- a quote in an attribute is not escaped, so that the rest of its text is unclear
- its encoding is unknown or wrong
- the root element is not `ids` in the namespace of IDS
- it names another version of IDS than 1.0 ([versions](ids/README.md#versions))

`to_xml` fails only if XML cannot represent the content: for most control characters, an IFC version that is
not one word, and a `usage` that is neither one of the three texts nor two words.

A value of a wrong type, such as `data_type=5`, is a `TypeError`.

## Python details

### Types

The [model](model/README.md) and the documentation of the standard use the names of Rust. This is what
they are in Python:

| Rust | Python |
| --- | --- |
| struct | immutable class; the constructor takes keyword arguments |
| enum with content: `Facet`, `Value` | one class per variant, e.g. `Facet.Entity`, with the content in `value` |
| value list, e.g. `Cardinality` | `str` with the text of the file, e.g. `"required"` |
| `NoticeKind` | `str` with the name, e.g. `"not allowed"` |
| `String` | `str` |
| `Vec` | `tuple`; parameters take any sequence |
| `Error` | `ids.Error`, a `ValueError` |

The documentation of a field names the texts of its value list. The lists accept other texts too,
because a file may contain them.

Documents, their parts and notices can be pickled, for example to send them to another process.

### Performance

Reading a field copies its value. In a loop, store large values such as `document.specifications` in a
variable.

`from_xml`, `to_xml` and `notices` release the GIL, so other threads can run in the meantime. `edit`,
`find_all` and `__replace__` do not. In `asyncio`, use a thread to avoid blocking the event loop:

```python
import asyncio


async def read(data: bytes) -> ids.Document:
    return await asyncio.to_thread(ids.Document.from_xml, data)
```

## Rust

The names are the same as in Python, except for those in the [table](#types) above. The types of the model
are in the module `model`. Documents are mutable:

```rust
use std::error::Error;
use std::fs;

use bimrails_ids::model::{IfcVersion, Property, Specification};
use bimrails_ids::{Document, find_all};

fn main() -> Result<(), Box<dyn Error>> {
    let mut document = Document::from_xml(fs::read("requirements.ids")?)?;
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

The [documentation of the crate](../crates/bimrails-ids/src/lib.rs) contains an example that writes a
specification. For the full Rust documentation, run `cargo doc --open -p bimrails-ids` in the
repository.
