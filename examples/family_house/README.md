# The requirements of Max Mustermann

Max wants to renovate his family house, and an architect will draw a model of it in IFC. This
example shows how the requirements for that model come together: Max writes his own, others add
theirs, and the modellers get a single IDS file.

```bash
just example
```

This needs the [setup](../../CONTRIBUTING.md#setup) of the repository. The program prints the story and
writes the files to `output/`, after it has deleted the old ones. It is also an integration test:
[`check.py`](check.py) stops with an error if a file is not valid by the official schema, if it does not
contain the right specifications, or if a type of the model was not used. It downloads the schemas from
buildingsmart.org, so it needs the internet.

People and requirements are made up. The names of the classes, property sets and properties are
those of IFC 4.3.

## The parties

| Party | Role | Code |
| --- | --- | --- |
| Max | client (Bauherr): says what he needs the model for | [`client_max.py`](client_max.py) |
| Linden | architect: collects the requirements of all parties | [`architect_linden.py`](architect_linden.py) |
| Brise | plans the ventilation, with an old program that writes IDS 0.9.7 | [`ventilation_brise.ids`](ventilation_brise.ids) |

## The story

[`__main__.py`](__main__.py) lists the steps in their order. The docstring of a step says what happens,
and the program prints it. Every step reads the files again, so it knows only what is in them.

| Step | File | What it shows |
| --- | --- | --- |
| `write_requirements` | `01-requirements.ids` | create a document from scratch, with all kinds of facets |
| `split_by_milestone` | `02-requirements-design.ids`, `03-requirements-handover.ids` | make smaller documents from a large one |
| `repair_ventilation` | `04-ventilation.ids` | find mistakes with `notices`, correct them with `edit`, convert the file to 1.0 |
| `merge` | `05-design.ids` | join documents and keep the identifiers unique |
| `list_properties` | – | search a document with `find_all` |
| `convert_for_brise` | `06-design-for-brise.ids` | write a file for a program that only reads 0.9.7 |

### What Max asks for

Each specification has a purpose, because information that nobody uses only costs work:

- The names of the storeys come from a list, so that all drawings use the same ones.
- Load-bearing walls have a fire rating such as `REI 60`, for the building permit.
- Spaces have a name, an area and a storey, for the living area.
- Building elements have a cost group of DIN 276. IDS leaves the name of a classification system open, so
  Max and Linden agree on `DIN 276`.
- Walls name their material, and none contains asbestos.
- Ventilation units have a serial number, but only at the handover, when they are installed.

### What the file of Brise needs

The library reads the file, although its title contains a `&` that is not escaped. It reports what it leaves
out, which is the element `colour` of the old program. It keeps everything else as it is, and
`notices` says what is wrong:

- The date is written as `03.05.2027`, and the numbers have a comma.
- The classes are not in upper case.
- The data type of the air volume is missing. The library cannot know it, because it does not contain the
  definitions of IFC. Linden looks it up.

For the names of the classes and properties, there is the
[IDS-Audit-tool](https://github.com/buildingSMART/IDS-Audit-tool) of buildingSMART. It finds a
property set that does not exist, for example, which `notices` cannot.
