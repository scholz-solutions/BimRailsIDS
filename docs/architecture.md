# Architecture

| Path | Content |
| --- | --- |
| `crates/bimrails-ids` | the library |
| `crates/bimrails-ids-derive` | derive macro for the `ids` annotations of the model |
| `bindings/python` | Python package and all tests |

## One model for all versions

The library has a single set of types for all versions of IDS. Each field carries annotations that
say where it is located in the XML and which rules apply to it:

```rust
/// The IFC data type in upper case, e.g. `IFCLABEL`.
#[ids(
    path = "@dataType",
    format = "upper",
    forbidden = "+cardinality=prohibited",
    required = "+value !+cardinality=prohibited | +cardinality=optional"
)]
pub data_type: Option<String>,
```

The derive macro `Ids` turns the annotations into two tables with one entry per field:

| Table | Content | Used by |
| --- | --- | --- |
| `rules::Member` | what the field means: its name, when it is required or forbidden, which texts it may have | `notices`, `node`, `xml` |
| `xml::binding::Binding` | where the field is in the XML; it refers to the `Member` | `xml` |

They are two tables because they change for different reasons: one with the rules of IDS, the other
with its XML. The code that reads, writes and checks contains no list of the fields.

A type and its annotations have three forms:

| Rust type | In the XML |
| --- | --- |
| struct, e.g. `Property` | an element, whose fields are attributes and children |
| enum whose variants have a `path`, e.g. `Facet` | a choice between elements |
| enum whose variants have a `value`, e.g. `Relation` | a text from a list, with the variant `Other` for all others |

## Annotations

Of a field:

| Annotation | Meaning |
| --- | --- |
| `path = "name/*"` | Where the value is: names of elements, separated by `/`. The last name can be an attribute (`@name`), several attributes whose texts are joined by a space (`@minOccurs @maxOccurs`), or `*` for children that are named by the variants. |
| `skip` | The field has no place that a `path` could name. Only `Document::version` has it. |
| `role = "class"` | How the value is used here. Conditions inside the value can test it. |
| `list` | The attribute holds several values, separated by spaces. |
| `sorted` | The values are written in the order of their variants. |
| `required`, `required = "condition"` | The field needs a value, always or under a condition. |
| `forbidden = "condition"` | The field must not have a value under this condition. |
| `values = "required prohibited"` | The allowed texts, if they are not all of the value list. |
| `format = "date"` | How the text has to look: a variant of `format::Format`. |
| `unique` | No two values in a document should be the same. |

Of a variant:

| Annotation | Meaning |
| --- | --- |
| `path = "entity"` | The element of the variant. |
| `most = "@applicability: 1"` | How many values of this variant a field may have. |
| `format = "date"` | As for a field. |
| `value = "required"` | The text of the variant in the API and, without `texts`, in the file. |
| `texts = "1 unbounded"` | The text in the file, if it is another one. |
| `other` | The variant takes all other texts. |

### Conditions

A condition is a list of clauses separated by `|` and holds if one of them does. A clause is a list of
tokens separated by spaces, which must all hold:

| Token | Holds |
| --- | --- |
| `0.9.7` | in this version |
| `@applicability`, `!@applicability` | in this role, or in any other |
| `+value`, `!+value` | if this field of the same struct has a value, or has none |
| `+cardinality=optional`, `!+base=xs:string` | if this field has this text, or does not have it |

The names are those of the model, not of the XML. `values`, `format`, `most` and `texts` can depend on
conditions too: they are a list of `condition: value`, separated by `|`, and the first part that holds
applies. `0.9.7: IFC4X3 | IFC4X3_ADD2` means `IFC4X3` in 0.9.7 and `IFC4X3_ADD2` otherwise.

An unknown field or token is a compile error. A role is not checked, so a misspelt role never holds.

## How to change something

**Add a field:** add it to its struct with a comment and its annotations. Reading, writing, `edit`,
`notices` and the Python class follow from them. Run `just stubs`, and update the
[diagram](model/README.md) if the field contains another entity.

**Add a rule:**

- If it is about one field and the other fields of its struct, use `required`, `forbidden` or `values`.
- If it is about the form of a text, use `format`. A new form is a variant of `Format` with its check
  and its name.
- If it is neither, it needs code in `notices`. So far, this is only the case for the limits of a
  restriction, whose form depends on `base`.
- If it needs to know IFC, it does not belong here ([why](#no-knowledge-of-ifc)).

Add the rule to the [list](ids/structure.md#rules-outside-of-the-schema) with its source.

**Add a version:**

1. Add it to `Version`, `Version::ALL` and `Version::name` in `model/document.rs`, and to `VERSIONS` in
   `condition.rs` of the derive macro.
2. Annotate what differs with a condition.
3. Make it the default if files should be written in it. A file without a version is read as the default.

## Modules of the library

Each module has one reason to change:

| Module | Content | Changes with |
| --- | --- | --- |
| `model` | the types with their annotations | the content of IDS |
| `rules` | evaluates the conditions of the annotations | the syntax of the conditions |
| `format` | checks how a text or number has to look | the data types of XML Schema that IDS uses |
| `node` | finds and changes values at any depth | what callers need for editing |
| `error` | the only error type | how errors are reported |
| `notices` | finds what is missing or wrong in a document | what people should be told |
| `xml` | reads and writes XML, based on the tables of the derive macro | XML and what programs make of it |

Only `xml` knows about XML. Except for the root element `ids` and the address of the schema, it
contains no names of IDS elements: they come from the annotations of the model.

`xml` builds on `notices`, `notices` on `model`, and `model` on `rules`, `format`, `node` and `error`,
never the other way round. The only thing these four know of the model is `Version`. `xml` needs
`notices` only for the type `Notice`, with which it reports ignored content. The hooks whose names start
with `layers` in `.pre-commit-config.yaml` list what each layer may use. The code generated by the
derive macro is the only connection from the model to `xml`.

Code that changes for the same reason belongs together, however long the file gets. Split a module or
type when its parts change for different reasons, not because of its size:

- **Together:** `Specification` contains the content of the elements `applicability` and
  `requirements`. An element that only groups fields in the XML gets no type of its own.
- **Together:** a facet has one type for the applicability and the requirements, with conditions for the
  fields that only one of them has. The schema has two types.
- **Apart:** `Usage` and `Cardinality` have the same three names, but one counts objects in the model and
  the other is about one object.

## Decisions

### Tolerant reading, strict writing

Files come from many programs. The reader therefore accepts elements in any order and small errors in the
XML, and it keeps values that IDS does not allow. An editor can only help to repair a file that it can open.

The writer uses the names, the places and the order of the schema and produces Canonical XML 1.0 with
indentation, so the same document always gives the same bytes. It fails if XML cannot represent the content.

`to_xml` does not depend on notices. It also writes unfinished documents, because people save drafts.
The [developer guide](ids/structure.md#obligations-of-programs) of IDS wants programs to write only valid files. The
program that uses the library has to decide this: `notices` tells it whether a file is finished.

### Ignored content is reported

`from_xml` returns what the document does not contain, because the developer guide forbids silent loss of
data. The model itself does not store such content. IDS allows no extensions, so writing it again would
give an invalid file.

The reader marks every element and attribute that it has read. What has no mark at the end is
reported, so no field can forget to do it.

### Limits that IDS does not support

A restriction of XML Schema can also have `totalDigits`, `fractionDigits`, `whiteSpace` and attributes such
as `fixed`. The developer guide excludes the first two, and the table in
[DataTypes.md](https://github.com/buildingSMART/IDS/blob/development/Documentation/ImplementersDocumentation/DataTypes.md)
does not contain `whiteSpace`. The model has no fields for them. `from_xml` reports them as ignored.

### No knowledge of IFC

The library does not check whether a class, a property set or a data type exists. The IDS-Audit-tool does
this with tables made from the IFC schemas. A copy here would have to be updated with every version of
IFC, and two programs could then disagree about the same file.

### Patterns

`format` checks patterns with the grammar of
[regular expressions in XML Schema](https://www.w3.org/TR/xmlschema-2/#regexs), because the manual of
IDS [refers to this dialect](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/restrictions.md).
This is stricter than the IDS-Audit-tool. It is written in .NET, and in our runs it accepted `(?:a)` and
`a+?`, which do not exist in XML Schema. A program that follows the standard can fail with such a
pattern.

### Older and newer versions

0.9.7 and 1.0 differ in one word, so both fit the same model. Drafts up to 0.9.6 have other elements and
attributes, and some of their files lack data that 1.0 requires, such as the classification system.
Converting them would mean inventing data. 1.1 is not released and can still change. `from_xml`
therefore refuses both instead of reading only a part of them.
[Versions](ids/README.md#versions) has the details.

A file that names no version, or an address without a number, is read as 1.0. The namespace is the same in
all versions and does not help.

### Differences from BimRailsGAEB

The library is built like
[BimRailsGAEB](https://github.com/scholz-solutions/BimRailsGAEB), which does the same for GAEB files.
It differs where IDS does:

| Here | There | Reason |
| --- | --- | --- |
| `from_xml` also returns the ignored content | only the document | The developer guide of IDS requires that users learn about losses. |
| no calculation, no packages of documents | calculates totals and creates a document from an earlier one | An IDS file contains no amounts and does not depend on other files. |
| no `convert`: `version` is a field that you set | `convert` returns what gets lost | Nothing gets lost between 0.9.7 and 1.0. |
| names are compared by the address of their namespace | by the prefix | IDS files mix two namespaces, and programs choose the prefixes. |

## Notices

`Notice` is the only type for hints to the user. The rules for the fields are annotations of the model, and
only the limits of a restriction need some code of their own.

`notices` checks the model and not the XML: what the reader tolerates, such as a wrong order of the
elements, is no notice, because the writer corrects it. It stores no result, so there is nothing to
update when the document changes. If there is no result at all, that is an `Error`.

The IDS schema has another [license](https://github.com/buildingSMART/IDS/blob/development/LICENSE.md)
and is therefore not in this repository. The tests download it.

## Breaking changes

A new field or variant in the model is a breaking change, like a changed or removed name, because Rust
users construct its structs and match its enums. `Version` and `NoticeKind` are
`#[non_exhaustive]`, so a new version or kind of notice breaks nobody.

## Python bindings

The library does not depend on Python. In `bindings/python`:

- `build.rs` reads the source code of the library. It generates a Python class for each type of the model
  and the module that contains them.
- `src/bridge.rs` converts values between Rust and Python.
- `src/document.rs` wraps the methods of a document, `src/functions.rs` the free functions.
- `_core.pyi` is generated from the compiled module by `just stubs`. CI fails if it is out of date.

Python objects are immutable because PyO3 copies a field when it is read. With mutable objects, a
change to `document.info.title` would only affect the copy and be lost without an error.
