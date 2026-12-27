# IDS

IDS (Information Delivery Specification) is a file format of buildingSMART. An IDS file says which
information a building model in the format IFC has to contain, so that software can check a model against it.

This documentation explains what the files are for and what they contain. The source is the
[repository of the standard](https://github.com/buildingSMART/IDS) with the schema, the user manual, the
developer guide and the test cases (branch `development`, 2026-12-23). Other sources are linked where
they are used. Where this documentation interprets a source, it says "our reading".

1. [Setting](context.md): the contracts, standards and authorities around IDS
2. [Structure](structure.md): the parts of a file, and the rules that the schema does not contain

## The basic idea

A file is a list of **specifications**. Each one has two parts:

1. **Applicability:** which objects is it about? For example, all load-bearing walls.
2. **Requirements:** what does each of them need? For example, a fire rating of REI 60 or REI 90.

Both consist of **facets**. A facet describes one aspect of an object: its class, an attribute, a property, a
classification, a material, or the larger object that it is part of.

## What IDS can and cannot say

The user manual calls IDS a standard for
[simple information requirements](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/README.md).
Its [limits](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/specifications.md#limitations)
are:

| Not possible | Example from the manual |
| --- | --- |
| geometry | no clashes between beams and pipes |
| calculated values and comparisons between objects | the total area of all offices is more than 300 m² |
| data outside of the model | the drawings match the latest revision |
| relations of a single discipline | every air handling unit has sensors |

An IDS file also does not say who has to deliver the information. It has only free text for this, for example
the `instructions` of a specification.

Three checks are easily confused:

| Check | Question | Tool |
| --- | --- | --- |
| schema | Is the file built correctly? | `notices` of this library, or any validator for XML Schema |
| content | Does the file make sense for IFC, for example do its classes exist? | [IDS-Audit-tool](https://github.com/buildingSMART/IDS-Audit-tool), in parts [`notices`](structure.md#rules-outside-of-the-schema) |
| model | Does a model meet the requirements? | a checker such as [IfcTester](https://docs.ifcopenshell.org/ifctester.html) |

## Versions

| Version | Status | In this library |
| --- | --- | --- |
| up to 0.9.6 | drafts, mostly with other elements and attributes | refused |
| 0.9.7 | [draft](https://standards.buildingsmart.org/IDS/0.9.7/ids.xsd) of 2023 and 2024 | read and written |
| 1.0 | [final standard](https://github.com/buildingSMART/IDS/releases), June 2024 | read and written, the default |
| 1.1 | in development on a [branch](https://github.com/buildingSMART/IDS/tree/ver/1.1.x), without a release (December 2026) | refused |

**Use 1.0.** It is the only final version. 0.9.7 matters for files and programs from the time before it. The
IDS-Audit-tool accepts both and, in our runs, advised to update files in 0.9.7 before passing them on.

**0.9.7 and 1.0** differ in one point: IFC 4.3 is called `IFC4X3` in 0.9.7 and `IFC4X3_ADD2` in 1.0. This applies to
the schema that buildingSMART publishes for 0.9.7. Earlier drafts had the same number but another
structure. The library reports their elements as ignored.

**Files up to 0.9.6** are not valid in 1.0. For example, they call the name of a property `name` instead of
`baseName`, and they have the cardinality in other places. Create them again with the program that they
come from.

**1.1** allows an additional attribute so far: `uri` also in the applicability.

The namespace is the same in all versions. Only the address of the schema in `xsi:schemaLocation` names the
version. It is optional and can be wrong: the test files in the release of 1.0 still named 0.9.7.

## Glossary

| Term | German | Meaning | In the library |
| --- | --- | --- | --- |
| specification | Spezifikation | one rule: which objects need what | `Specification` |
| applicability | Anwendungsbereich | selects the objects | `Specification.applicability` |
| requirements | Anforderungen | what these objects need | `Specification.requirements` |
| facet | Facette | describes one aspect of an object | `Facet` |
| cardinality of a specification | | whether the model must, may or must not contain such objects | `Usage` |
| cardinality of a facet | | whether an object must, may or must not have it | `Cardinality` |
| restriction | Einschränkung | several allowed values, e.g. a list or limits | `Restriction` |
| class, entity | Klasse | kind of an object in IFC, e.g. `IFCWALL` | `Entity.name` |
| predefined type | vordefinierter Typ | subdivision of a class, e.g. `SOLIDWALL` | `Entity.predefined_type` |
| property set | Merkmalliste | named group of properties, e.g. `Pset_WallCommon` | `Property.property_set` |
| property | Merkmal | a value in a property set | `Property` |
| data type | Datentyp | kind of a value in IFC, e.g. `IFCLABEL` | `Property.data_type` |
| milestone | Meilenstein | when the information is needed | `Info.milestone` |

The German terms are our translation. IDS has no official German version that we know of.
