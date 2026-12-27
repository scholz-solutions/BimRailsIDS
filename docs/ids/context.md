# Setting

An IDS file is one attachment among other documents. This page says which ones, and who uses it when.

We did not read the standards that have to be bought (ISO 19650, ISO 7817, ISO 29481, DIN 276). What
this page says about them comes from the public sources that are linked.

## Who uses a file, and when

[ISO 19650](https://ukbimframework.org/wp-content/uploads/2020/02/ISO_19650_Guidance_Part_2_Processes_for_Project_Delivery_ThirdEdition.pdf)
orders the exchange of information in a project. The numbers are those of its part 2, from the guidance of the
UK BIM Framework. Where IDS fits in is our reading:

| Step | Who | IDS |
| --- | --- | --- |
| Information requirements for the tender (5.2.1) | client | attaches a file |
| Order to a subcontractor | contractor | passes the file on or adds to it |
| Work on the model | author of the model | checks the model before the delivery |
| Review and authorisation (5.7.2) | contractor | checks the model |
| Review and acceptance (5.7.4) | client | checks the model with the same file |

`milestone` applies to a whole file. If a client wants different information at each milestone, it needs one file
for each. The British Department for Education publishes its
[requirements](https://github.com/DFE-EducationEstates/InformationModelAssurance) like this, for three stages of a
project.

## What the files are used for

An IDS file is mostly a list of what a model must at least contain. It can also work like a mask that
keeps things out:

| Use | Example | In IDS |
| --- | --- | --- |
| minimum content | There is [at least one fire door](https://helpcenter.bimcollab.com/articles/327351). | a required specification |
| minimum information | External load-bearing walls [have a fire rating](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/specifications.md). | requirements |
| excluded content | There are [no generic elements](https://helpcenter.bimcollab.com/articles/327351) (`IFCBUILDINGELEMENTPROXY`). | a prohibited specification |
| division of work | The structural model has no doors, because they are in the model of the architect. | one file for each model, with a prohibited specification for the classes of the others |

The last use is our reading. The German federal building authorities divide a building into
[models of the disciplines](https://bundesbau.de/fileadmin/user_upload/BIM_Roadmap/bbau_ah_modellierungsvorgaben_231107_zh.pdf)
(PDF, table 2), but do not mention IDS there. IDS has no rule for "only these classes", so a file has to list
the classes that are not allowed. We have not found this use in published files of clients. The [example](../../examples/family_house/README.md) shows this.

## Related documents and standards

| Name | What it is | Relation to IDS |
| --- | --- | --- |
| EIR, German AIA (Auftraggeber-Informationsanforderungen) | says [which information the client needs, when and in which quality](https://www.bimdeutschland.de/bim-wissen/auftraggeber-informationsanforderungen) | IDS expresses a part of it so that software can check it. |
| BEP, German BAP (BIM-Abwicklungsplan) | describes [how the contractor meets the EIR](https://www.bimdeutschland.de/bim-wissen/bim-abwicklungsplan) | It is no IDS file. It can say which file is used when (our reading). |
| Level of information need (LOIN), [EN ISO 7817-1](https://standards.iteh.ai/catalog/standards/cen/597c601c-1996-4b43-a8fb-7630ffd69d0f/en-iso-7817-1-2024) | requirements on geometry, on alphanumerical information and on documents | IDS covers [only the alphanumerical part](https://forums.buildingsmart.org/t/iso-7817-3-under-development-and-ids/5533). |
| [IFC](https://openbim-knowledgebase.org/en/docs/bimcert-manual-2024/chapter-1-introduction-openbim-and-buildingsmart/chapter-1-2-the-history-of-ifc/), ISO 16739-1 | the format of the model | A specification names the versions of IFC that it is written for. |
| MVD | a subset of the IFC schema that a program supports | It is [complementary to IDS](https://repositum.tuwien.at/bitstream/20.500.12708/189486/1/van%20Berlo-2023-IDS%20%20Information%20Delivery%20Specification-vor.pdf). |
| IDM, [EN ISO 29481](https://standards.iteh.ai/catalog/standards/cen/1c0bda47-65d7-4643-bae8-0aec7557a8c3/en-iso-29481-1-2025) | a method to [describe processes](https://openbim-knowledgebase.org/en/docs/bimcert-manual-2024/chapter-2-basic-knowledge/chapter-2-4-technical-basics-of-openbim/) and the information exchanged in them | IDS has no process. |
| bSDD | the buildingSMART Data Dictionary, a service with definitions of classes and properties | `uri` can refer to a definition. A checker [does not use it](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/classification-facet.md). |
| BCF | a format for messages about a model | A checker may save its results in it, but [IDS does not say how](https://github.com/buildingSMART/IDS/blob/development/Documentation/ImplementersDocumentation/developer-guide.md#checking-ids-against-ifc). |

IDS is a standard of buildingSMART and not of ISO. In June 2024, buildingSMART
[wrote](https://github.com/buildingSMART/IDS/releases/tag/v1.0.0) that there are talks to publish it as a standard of
CEN or ISO. We found nothing newer.

An IDS file is no contract. We found no source that gives it legal force, so the parties have to agree
on it, for example as an annex to the EIR (our reading).

## Germany

### Federal buildings and the BIM-Portal

- For federal buildings, the client attaches a catalogue of information requirements to the AIA. It is
  ordered by service phases and use cases, and rules for checks can be derived from it
  ([concept, PDF](https://fib-bund.de/Inhalt/Themen/BIM_fuer_Bundesbauten/BIM_AH_LOIN-Konzept.pdf)).
- The BIM-Portal of the federal government exports IDS
  [since version 3.4.3](https://www.bimdeutschland.de/ifc-43-der-offene-standard-fuer-infrastruktur) of April 2025.
  Its export into `milestone` and `purpose` is
  [experimental](https://www.bimdeutschland.de/release-note-3110-flexibler-arbeiten-einfacher-exportieren) and off by
  default, and the portal warns of possible errors in a validation. We do not know which version of IDS it writes.

### Service phases of the HOAI

The HOAI is the German fee regulation for architects and engineers, and its service phases (Leistungsphasen,
LPH) structure a project. We found no source that connects it with IDS. The connection is indirect: the
client orders its requirements by phase, and each phase can become a `milestone`. IDS has no list of
milestones, so the parties have to agree on the texts.

### Cost groups of DIN 276

DIN 276 orders the costs of a building into groups. A model can contain the group of an object in two
ways, and the facet has to fit:

| In the model | Facet |
| --- | --- |
| as a classification | `Classification` with the name of the `system` |
| as a property | `Property` with the name that the AIA prescribe |

`system` has to be the same text as in the model. The manual has examples for other systems only, such as
Uniclass, and we found no official name for DIN 276. Agree on one text, and do not correct the text of others.

The bSDD has no dictionary of DIN for it. Its
[list](https://api.bsdd.buildingsmart.org/api/Dictionary/v1) contains "Bauteiltypen nach DIN 276+x" by the
association CAFM RING (December 2026).

## Authorities

We found no country with a general duty to use IDS. These authorities work with it:

| Where | Use |
| --- | --- |
| Finland | The project RAVA3.5 publishes [national rules for building permits](http://rava3pro.fi/) as an IDS file, in the version 3.5.3 of 30 June 2026. |
| United Kingdom | The Department for Education publishes [files for school buildings](https://github.com/DFE-EducationEstates/InformationModelAssurance), one for each of three project stages (June 2026). |
| Vienna | The requirements for digital building permits are [also an IDS file](https://ucm.buildingsmart.org/use-case-details/3297/en). It is a pilot operation (October 2025). |
| North Rhine-Westphalia | A study with real projects [checked models with IDS](https://www.bsdplus.de/news/nrw-zeigt-bim-gestuetzter-bauantrag-funktioniert-in-der-praxis.html) before the building application. |
| Netherlands | A [plan for pilots](https://omgevingsweb.nl/wp-content/uploads/2026/02/1099024.pdf) (PDF, November 2025) asks whether cities can check building applications with an IDS file of Rotterdam. |

This list is not complete. We searched in English and German and could not open the pages of all
authorities.

## Versions of IFC

| In IDS | IFC | Standard |
| --- | --- | --- |
| `IFC2X3` | 2x3 | ISO/PAS 16739:2005 |
| `IFC4` | 4 ADD2 TC1 | ISO 16739-1:2018 |
| `IFC4X3_ADD2` | 4.3 ADD2 | ISO 16739-1:2024 |

The names of the standards are from the
[BIMcert handbook](https://openbim-knowledgebase.org/en/docs/bimcert-manual-2024/chapter-1-introduction-openbim-and-buildingsmart/chapter-1-2-the-history-of-ifc/),
which says that the first two were in practical use in 2024. The rules of Vienna are for these two.

IFC 2x3 lacks some classes that IDS may still name, such as `IFCAIRTERMINAL`. A
[table](https://github.com/buildingSMART/IDS/blob/development/Documentation/ImplementersDocumentation/ifc2x3-occurrence-type-mapping-table.md)
of the standard says what a checker has to look for instead.
