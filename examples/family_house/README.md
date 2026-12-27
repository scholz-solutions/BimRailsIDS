# The house of Max Mustermann

The family house of Max Mustermann has four IFC models: architecture, structure, heating with plumbing and
ventilation, and electricity. There is one IDS file for each. Like a mask, it says what the model must contain,
what it must not contain, and which information its objects need.

```bash
just example
```

This needs the [setup](../../CONTRIBUTING.md#setup) of the repository. [`house.py`](house.py) contains the
rules, and [`__main__.py`](__main__.py) writes them to `output/`. The program stops with an error if a file is
not valid by the official schema, if its content changes when it is read, or if a type of the library was not
used. It downloads the schema from buildingsmart.org, so it needs the internet.

The rules are made up. The names of the classes, property sets and properties are those of IFC4.

## What belongs in which model

The structural engineer uses other objects than the architect or the electrician. An object that is in two models by
mistake is counted twice. Only the load-bearing parts are in two of them on purpose. The content of the architecture
model and of the models for the building services is based on the
[example of the German federal building authorities](https://bundesbau.de/fileadmin/user_upload/BIM_Roadmap/bbau_ah_modellierungsvorgaben_231107_zh.pdf)
(PDF, table 2). The rest is made up:

| File | May contain | Must contain |
| --- | --- | --- |
| `architecture.ids` | walls, slabs, beams, columns, roof, stairs, doors, windows, coverings, furniture, rooms | rooms, walls and windows |
| `structure.ids` | load-bearing walls, slabs, beams, columns, foundations | load-bearing walls and foundations |
| `hvac.ids` | pipes, ducts, air terminals, radiators, sanitary objects, equipment | pipes or ducts |
| `electrical.ids` | cable trays, distribution boards, lights, outlets, switches, sensors, solar panels | outlets and smoke detectors |

All four must also contain the storeys, with the same names.

IDS cannot say "only these classes". It can only prohibit classes. That is why `house.py` has a list of classes for
each model, and each file prohibits the classes that are only in the other lists. A class that is in no list is not
prohibited.

Objects without a class of their own (`IFCBUILDINGELEMENTPROXY`) are prohibited, because nobody can filter or count them.
In the models for pipes and cables, there is one exception: such objects ask for openings in walls and slabs, with the
type `PROVISIONFORVOID`. This is
[common in Germany](https://www.bayika.de/bayika-wAssets/docs/aktuelles/2022/2022-07-27_Guideline-Modellbasierte-Schlitz-und-Durchbruchsplanung-in-der-openBIM-Methode_V09.pdf)
(PDF).

IDS does not count subclasses, and some programs write walls as `IFCWALLSTANDARDCASE`. The rules therefore name
both classes of walls. IFC4 has such a second class for doors, windows, slabs, beams and columns too, which the
example leaves out to stay small.

## How to write a rule

| Rule | In IDS |
| --- | --- |
| There are no doors in the structural model. | a specification with `usage="prohibited"` and no requirements |
| There is at least one smoke detector. | `usage="required"` and no requirements |
| Every room has a number, a name and an area. | `usage="required"` with requirements |
| Objects without a class only ask for openings. | `usage="optional"` with a requirement for the type |
| All walls in the structural model are load-bearing. | a `Property` with the value `true` |
| Windows have a U-value of at most 0.95. | a `Property` with a restriction |
| If a window has a security rating, it is written as `RC 2` or `RC 2 N`. | `cardinality="optional"` |
| No room keeps the name `Raum` (room). | `cardinality="prohibited"` |
| Foundations name their concrete. | `Material` with a pattern |
| Pipes belong to a system. | `PartOf` |
| Walls, doors and windows have a cost group. | `Classification` |

## Check a model

The library does not check models. For that, there are programs such as
[IfcTester](https://docs.ifcopenshell.org/ifctester.html).
