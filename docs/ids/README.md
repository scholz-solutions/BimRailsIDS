# IDS

IDS (Information Delivery Specification) is a file format of buildingSMART. An IDS file has the
extension `.ids` and is written in XML. It says which information a building model in the format IFC has to
contain, so that software can check a model against it.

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

This specification says that every wall needs a fire rating:

```xml
<ids:specification ifcVersion="IFC4" name="Fire rating of walls">
  <ids:applicability maxOccurs="unbounded" minOccurs="1">
    <ids:entity>
      <ids:name>
        <ids:simpleValue>IFCWALL</ids:simpleValue>
      </ids:name>
    </ids:entity>
  </ids:applicability>
  <ids:requirements>
    <ids:property dataType="IFCLABEL">
      <ids:propertySet>
        <ids:simpleValue>Pset_WallCommon</ids:simpleValue>
      </ids:propertySet>
      <ids:baseName>
        <ids:simpleValue>FireRating</ids:simpleValue>
      </ids:baseName>
    </ids:property>
  </ids:requirements>
</ids:specification>
```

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
| schema | Is the file built correctly? | any validator for XML Schema; `notices` finds the same mistakes in the model of this library, without the schema |
| content | Does the file make sense for IFC, for example do its classes exist? | [IDS-Audit-tool](https://github.com/buildingSMART/IDS-Audit-tool), in parts [`notices`](structure.md#rules-outside-of-the-schema) |
| model | Does a model meet the requirements? | a checker such as [IfcTester](https://docs.ifcopenshell.org/ifctester.html) |

## Versions

**1.0** is the only final version ([June 2024](https://github.com/buildingSMART/IDS/releases)), and the only one
that the library reads and writes. `from_xml` refuses a file that names another one:

| Version | Why not |
| --- | --- |
| up to 0.9.7 | drafts. The [schema of 0.9.7](https://standards.buildingsmart.org/IDS/0.9.7/ids.xsd) itself says that it must not be used in production. Create the file again with a current program. |
| 1.1 | in development on a [branch](https://github.com/buildingSMART/IDS/tree/ver/1.1.x), without a release (December 2026) |

The namespace is the same in all versions. Only the address of the schema in `xsi:schemaLocation` names the
version. It is optional, and the library reads a file without it as 1.0.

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
