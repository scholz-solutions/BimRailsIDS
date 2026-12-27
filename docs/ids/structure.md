# Structure

This page describes the content of a file with the names of the library. The abbreviations in the
last column of the [rules](#rules-outside-of-the-schema) name the sources, and the pages of the
[user manual](https://github.com/buildingSMART/IDS/tree/development/Documentation/UserManual) explain
the content in detail.

## Parts of a file

```mermaid
flowchart TD
    document[Document] --> info[Info: title, author, date, milestone, …]
    document --> specification[Specification: name, versions of IFC, usage]
    specification --> applicability[Applicability: facets]
    specification --> requirements[Requirements: facets]
```

- `Info` describes the file. Only the title is required. `version` counts the versions of the content and is
  not the version of IDS.
- The [name and the versions of IFC](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/specifications.md)
  are required in a specification. `description` says why the information is needed, and `instructions` what
  to do.
- `usage` says whether the model has to contain such objects. In the XML, it is `minOccurs` and `maxOccurs` of
  the applicability ([table](../guide.md#usage-of-a-specification)).

Each specification stands alone: it does not depend on the others, and their order has no meaning
(our reading).

## Facets

| Facet | Describes | Fields | Worth knowing |
| --- | --- | --- | --- |
| [`Entity`](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/entity-facet.md) | the IFC class | `name`, `predefined_type` | Subclasses do not count. The predefined type can also be a text of the user's own. |
| [`Attribute`](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/attribute-facet.md) | an attribute of the class, e.g. `Name` | `name`, `value` | Without a value, the attribute must have any value that is not empty. |
| [`Property`](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/property-facet.md) | a property or quantity | `property_set`, `name`, `data_type`, `value` | Measures are in SI units. The prefixes `Pset_` and `Qto_` are reserved for the sets of the standard. |
| [`Classification`](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/classification-facet.md) | a reference to a classification | `system`, `value` | If the model contains the hierarchy of the codes, those below the value count too: `EF_25_10_25` fits `EF_25_10`. Otherwise the code has to be the same ([test cases](https://github.com/buildingSMART/IDS/tree/development/Tests/classification)). |
| [`Material`](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/material-facet.md) | a material | `value` | The value is its name or its category. |
| [`PartOf`](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/partof-facet.md) | a larger object | `entity`, `relation` | Indirect relations count too, e.g. wall, storey, building. With a `relation`, only those of this kind count: a storey is part of the building by another kind than the wall of the storey. |

A requirement can also have a `cardinality` ([table](../guide.md#cardinality-of-a-requirement)),
`instructions` and, for a property, a classification and a material, a `uri`. An `Entity` has only
`instructions`.

The applicability can contain only one `Entity`, and its facets have a fixed order in the XML. In the
requirements, any number and any order is valid.

## Values

A value is a single text or a restriction. The restriction comes from
[XML Schema](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/restrictions.md).
Its `base` decides which limits it can have
([source](https://github.com/buildingSMART/IDS/blob/development/Documentation/ImplementersDocumentation/DataTypes.md)):

| `base` | List | Pattern | Smallest and greatest value | Length |
| --- | --- | --- | --- | --- |
| `xs:string` | yes | yes | no | yes |
| `xs:double`, `xs:integer` | yes | yes | yes | no |
| `xs:date`, `xs:dateTime`, `xs:time`, `xs:duration` | yes | yes | yes | no |
| `xs:boolean` | no | yes | no | no |

`xs:decimal`, `xs:float` and `xs:anyURI` are not in this table, but the library accepts them. The
IDS-Audit-tool accepts the first two only where no data type is known, e.g. for a material, so use `xs:double`
for numbers. For `IFCURIREFERENCE`, it demands `xs:anyURI`, although the table has `xs:string`.

Values are compared [with regard to upper and lower case](https://github.com/buildingSMART/IDS/tree/development/Tests),
and equal numbers may differ by a
[small tolerance](https://github.com/buildingSMART/IDS/blob/development/Documentation/ImplementersDocumentation/tolerance.md).
A checker does this, not this library.

## Rules outside of the schema

A file can be valid by the schema and still be wrong. The sources of these rules are:

- **M:** the [user manual](https://github.com/buildingSMART/IDS/tree/development/Documentation/UserManual)
- **G:** the [developer guide](https://github.com/buildingSMART/IDS/blob/development/Documentation/ImplementersDocumentation/developer-guide.md)
  or the [table of data types](https://github.com/buildingSMART/IDS/blob/development/Documentation/ImplementersDocumentation/DataTypes.md)
- **T:** the [test cases](https://github.com/buildingSMART/IDS/tree/development/Tests)
- **A:** the [IDS-Audit-tool](https://github.com/buildingSMART/IDS-Audit-tool), with the number of its error

`notices` reports a violation of these:

| Rule | Source |
| --- | --- |
| A specification is required, optional or prohibited. Other numbers of objects are not allowed. | M, G, A 301 |
| The applicability has at least one facet. | A 101 |
| A prohibited specification has no requirements. | T, A 204 |
| An optional specification has requirements. | A 204 |
| The name of a class is in upper case. In a restriction, `notices` checks the enumerations, but not the patterns. | M, T, A 103 |
| The classification system is not empty. The library applies this to all names. In a restriction, it checks only the enumerations. | A 106 |
| A property with a value has a data type. | M, A 203 |
| An optional property has a data type. | M, A 202 |
| A prohibited property has neither a value nor a data type. | M, A 202 |
| An optional attribute, classification or material has a value. An empty one is not reported. | M, A 202 |
| A restriction has a `base`. For names, it is `xs:string`. | A 303 |
| A restriction has at least one limit. | A 304 |
| The limits of a restriction fit its `base`, as in the [table above](#values). | G |
| `length` excludes the other two lengths, and an inclusive limit the exclusive one on the same side. | [XML Schema](https://www.w3.org/TR/xmlschema-2/#minExclusive-coss) |
| The values of a restriction are written as its `base` demands, e.g. `0.25` and not `0,25`. | G |
| Patterns are regular expressions of XML Schema. | M |
| The lower limit of a restriction is not above the upper one, e.g. no minimum of 5 with a maximum of 1. Durations and times with a time zone are not compared. | [XML Schema](https://www.w3.org/TR/xmlschema-2/#rf-minInclusive) |
| Identifiers are not repeated in a file. The file is still valid. | M |

`notices` does not check these, because they depend on the content of IFC. The IDS-Audit-tool checks
most of them, and [a reviewer](../guide.md#check-values-with-a-reviewer) can check them too:

| Rule | Source |
| --- | --- |
| Classes, predefined types, attributes and data types exist in every version of IFC that the specification names. | M, T, A 103 |
| Property sets with the prefix `Pset_` or `Qto_` and their properties are those of the standard. | M, A 401 (only `Pset_`) |
| `base` and the values fit the data type of the property or attribute. | G, T, A 303, A 305 |
| The larger object fits the relation. | A 201 |
| The applicability and the requirements can apply to the same class. | T, A 201 |

IDS assumes that a model is valid IFC, so a checker does not have to look for other errors in it
([manual](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/specifications.md)).

## Contradictions in the sources

| Topic | Sources | In the library |
| --- | --- | --- |
| requirements in a prohibited specification | The manual says that they are ignored. A test case and the IDS-Audit-tool say that the file is invalid. | not allowed |
| patterns for numbers | The table of data types allows them. Two test cases with a pattern for a number are invalid, but their `base` is also `xs:string` ([issue 476](https://github.com/buildingSMART/IDS/issues/476), open in December 2026). | allowed |
| true and false | The manual writes `TRUE`. The table of data types and the test cases have `true`. | not checked; [a reviewer](../guide.md#check-values-with-a-reviewer) can do it |
| restriction as a data type | The manual allows it. The schema does not. | not possible |
| number of relations of `PartOf` | The manual names 6. The schema has 5 values, because one of them combines two. | 5 values |

## Obligations of programs

The
[developer guide](https://github.com/buildingSMART/IDS/blob/development/Documentation/ImplementersDocumentation/developer-guide.md#authoring-ids)
sets rules for programs that write IDS files:

| Obligation | What the library does | What your program has to do |
| --- | --- | --- |
| Read and write only valid files. Tell the user about every repair. | `notices` says whether the document is valid. | Show the notices, and do not pass on a file that has any except `repeated`. Whether an `objection` matters depends on the reviewer. |
| No extensions of your own. | It writes nothing that IDS does not have. | Store additional data elsewhere. |
| No loss of data. | It keeps the content that IDS documents, and drops [the rest](../guide.md#what-gets-lost). | Keep the original file if it may contain more. |
| Keep the order of the schema. | `to_xml` does this. | |

The library corrects some errors without a notice, such as a wrong order of the elements. If your users have to know
about each one, validate the file against the schema before you read it.
