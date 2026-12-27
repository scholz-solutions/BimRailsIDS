# Model

This diagram shows the entities of the model and how they relate. The document (green) contains everything
else. The facets are blue. A line means that one object contains the other. IDS has no references between the
parts of a file, so there are no others.

All types and fields are described in the
[Python API](../../bindings/python/python/bimrails_ids/_core.pyi) and in the Rust documentation
(`cargo doc --open -p bimrails-ids`). The [glossary](../ids/README.md#glossary) explains the terms. To
find the field for an XML element, search for the name of the element in the
[source of the model](../../crates/bimrails-ids/src/model).

```mermaid
erDiagram
    direction LR
    classDef root fill:#d3f9d8,stroke:#2b8a3e,color:#1b1b1b
    classDef facet fill:#d0ebff,stroke:#1971c2,color:#1b1b1b
    Document:::root {
    }
    Specification {
        String identifier "@identifier"
    }
    Entity:::facet {
    }
    PartOf:::facet {
    }
    Classification:::facet {
    }
    Attribute:::facet {
    }
    Property:::facet {
    }
    Material:::facet {
    }
    Document ||--|| Info : has
    Document ||--o{ Specification : has
    Specification ||--o{ Facet : applicability
    Specification ||--o{ Facet : requirements
    Facet ||--o| Entity : is
    Facet ||--o| PartOf : is
    Facet ||--o| Classification : is
    Facet ||--o| Attribute : is
    Facet ||--o| Property : is
    Facet ||--o| Material : is
    PartOf ||--|| Entity : has
    Entity ||--o{ Value : has
    Classification ||--o{ Value : has
    Attribute ||--o{ Value : has
    Property ||--o{ Value : has
    Material ||--o| Value : has
    Value ||--o| Restriction : "can be"
    Restriction ||--o{ Enumeration : has
```

- A `Facet` is exactly one of `Entity`, `PartOf`, `Classification`, `Attribute`, `Property` and `Material`.
- A `Value` is a text or a `Restriction`.
- `identifier` is no key. It is optional, and files that are merged can have the
  [same one](../guide.md#merge-files).
- The value lists are left out: `Version`, `Usage`, `IfcVersion`, `Cardinality`, `Relation` and `BaseType`. A
  field shows only the texts that IDS has. Other texts of a file are kept in the variant `Other`, except in
  `Version`.
