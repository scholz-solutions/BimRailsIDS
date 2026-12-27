"""Max, the client (Bauherr): says what the model of his house has to contain."""

import bimrails_ids as ids
import files

# Classes of the building elements that need a cost group.
ELEMENTS = ids.Restriction(
    base="xs:string",
    enumerations=["IFCDOOR", "IFCROOF", "IFCSLAB", "IFCWALL", "IFCWINDOW"],
)


def write_requirements() -> None:
    """Max wants to renovate his house. Before anybody draws a model of it, he writes down
    which information he needs, and what for.
    """
    info = ids.Info(
        title="The house of Max Mustermann",
        copyright="Max Mustermann",
        version="1",
        author="max@mustermann.example.com",
        date="2027-04-12",
        purpose="Costs, building permit and operation",
    )
    document = ids.Document(info=info, specifications=REQUIREMENTS)
    files.write("01-requirements.ids", document)


def split_by_milestone() -> None:
    """Not all of it is known at the same time. IDS has one milestone per file, so Max makes
    a file for the design and one for the handover. Both ask for the fire rating.
    """
    document = files.read("01-requirements.ids")
    for number, (milestone, identifiers) in enumerate(MILESTONES.items(), start=2):
        part = document.__replace__(
            info=document.info.__replace__(milestone=milestone),
            specifications=[
                it for it in document.specifications if it.identifier in identifiers
            ],
        )
        files.write(f"{number:02}-requirements-{milestone.lower()}.ids", part)


def specification(
    identifier: str, name: str, applicability: list, requirements: list, **others: str
) -> ids.Specification:
    """A specification for IFC 4.3, the only version that Max accepts."""
    return ids.Specification(
        identifier=identifier,
        name=name,
        ifc_versions=["IFC4X3_ADD2"],
        applicability=applicability,
        requirements=requirements,
        **others,
    )


REQUIREMENTS = [
    specification(
        "1",
        "Storeys have the agreed names",
        [ids.Entity(name="IFCBUILDINGSTOREY")],
        [
            ids.Attribute(
                name="Name",
                value=ids.Restriction(
                    base="xs:string",
                    enumerations=[
                        ids.Enumeration(value="KG", documentation="Basement"),
                        ids.Enumeration(value="EG", documentation="Ground floor"),
                        ids.Enumeration(value="DG", documentation="Attic"),
                    ],
                ),
            )
        ],
        description="The names are the same on all drawings and in all lists.",
    ),
    specification(
        "2",
        "Fire rating of load-bearing walls",
        [
            ids.Entity(name="IFCWALL"),
            ids.Property(
                property_set="Pset_WallCommon",
                name="LoadBearing",
                value="true",
                data_type="IFCBOOLEAN",
            ),
        ],
        [
            ids.Property(
                property_set="Pset_WallCommon",
                name="FireRating",
                value=ids.Restriction(
                    base="xs:string",
                    patterns=["REI (30|60|90|120)"],
                    documentation="A class of EN 13501-2, for example REI 60",
                ),
                data_type="IFCLABEL",
            )
        ],
        description="For the building permit.",
    ),
    specification(
        "3",
        "Spaces have a name, an area and a storey",
        [ids.Entity(name="IFCSPACE")],
        [
            ids.Attribute(
                name="LongName", value=ids.Restriction(base="xs:string", min_length="3")
            ),
            ids.Property(
                property_set="Qto_SpaceBaseQuantities",
                name="NetFloorArea",
                value=ids.Restriction(base="xs:double", min_exclusive="0"),
                data_type="IFCAREAMEASURE",
                instructions="In square metres, without the walls.",
            ),
            ids.PartOf(
                entity=ids.Entity(name="IFCBUILDINGSTOREY"),
                relation="IFCRELAGGREGATES",
            ),
        ],
        description="For the living area.",
    ),
    specification(
        "4",
        "Elements have a cost group",
        [ids.Entity(name=ELEMENTS)],
        [
            ids.Classification(
                system="DIN 276",
                value=ids.Restriction(base="xs:string", patterns=["3[1-9][0-9]"]),
                instructions="The three digits of the cost group, for example 334.",
            )
        ],
        description="For the cost calculation. IDS does not say what the system is called, so "
        "Max and Linden agreed on a name.",
    ),
    specification(
        "5",
        "Walls name their material, and nothing contains asbestos",
        [ids.Entity(name="IFCWALL")],
        [
            ids.Material(),
            ids.Material(value="Asbestos", cardinality="prohibited"),
        ],
        description="The house is from 1974, when asbestos was still allowed.",
    ),
    specification(
        "6",
        "Ventilation units can be serviced",
        [ids.Entity(name="IFCUNITARYEQUIPMENT", predefined_type="AIRHANDLER")],
        [
            ids.Property(
                property_set="Pset_ManufacturerOccurrence",
                name="SerialNumber",
                data_type="IFCIDENTIFIER",
            ),
            ids.Property(
                property_set="Pset_ManufacturerOccurrence",
                name="AcquisitionDate",
                value=ids.Restriction(base="xs:date", min_inclusive="2027-01-01"),
                data_type="IFCDATE",
                cardinality="optional",
            ),
        ],
        description="For the maintenance contract.",
    ),
]

MILESTONES = {
    "Design": {"1", "2", "3", "4", "5"},
    "Handover": {"2", "6"},
}
