"""The rules for the four models of the house: what each one must contain, what it must not
contain, and which information its objects need.
"""

from collections.abc import Sequence

import bimrails_ids as ids

Requirements = Sequence[
    ids.Attribute
    | ids.Classification
    | ids.Entity
    | ids.Material
    | ids.PartOf
    | ids.Property
]

# IDS does not count subclasses, and some programs write the second name.
WALLS = ["IFCWALL", "IFCWALLSTANDARDCASE"]

# What belongs in which model. Some classes are in two of them, because the architect draws all
# walls, slabs, beams and columns, and the structural engineer calculates those that carry
# loads.
CLASSES = {
    "architecture": [
        *WALLS,
        "IFCBEAM",
        "IFCCOLUMN",
        "IFCCOVERING",
        "IFCDOOR",
        "IFCFURNITURE",
        "IFCROOF",
        "IFCSLAB",
        "IFCSPACE",
        "IFCSTAIR",
        "IFCWINDOW",
    ],
    "structure": [*WALLS, "IFCBEAM", "IFCCOLUMN", "IFCFOOTING", "IFCSLAB"],
    "hvac": [
        "IFCAIRTERMINAL",
        "IFCDUCTSEGMENT",
        "IFCPIPESEGMENT",
        "IFCSANITARYTERMINAL",
        "IFCSPACEHEATER",
        "IFCUNITARYEQUIPMENT",
    ],
    "electrical": [
        "IFCCABLECARRIERSEGMENT",
        "IFCELECTRICDISTRIBUTIONBOARD",
        "IFCLIGHTFIXTURE",
        "IFCOUTLET",
        "IFCSENSOR",
        "IFCSOLARDEVICE",
        "IFCSWITCHINGDEVICE",
    ],
}


def document_for(model: str) -> ids.Document:
    """The IDS file for one of the models in `CLASSES`."""
    others = {it for classes in CLASSES.values() for it in classes}
    nothing_else = rule(
        "ALL-02",
        "Nothing that belongs in another model",
        [one_of(sorted(others.difference(CLASSES[model])))],
        usage="prohibited",
        instructions="Delete these objects, or do not export them.",
    )
    info = ids.Info(
        title=f"House of Max Mustermann: {model} model",
        version="1",
        author="max@mustermann.example.com",
        date="2026-12-01",
        milestone="Building permit",
        purpose="Coordination of the models",
    )
    return ids.Document(
        info=info, specifications=[STOREYS, nothing_else, *RULES[model]]
    )


def rule(
    identifier: str,
    name: str,
    applicability: list[ids.Entity],
    requirements: Requirements = (),
    **others: str,
) -> ids.Specification:
    """A specification for IFC4, the version of all models."""
    return ids.Specification(
        identifier=identifier,
        name=name,
        ifc_versions=["IFC4"],
        applicability=applicability,
        requirements=requirements,
        **others,
    )


def one_of(classes: list[str]) -> ids.Entity:
    """All objects of these classes."""
    return ids.Entity(name=ids.Restriction(base="xs:string", enumerations=classes))


STOREYS = rule(
    "ALL-01",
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
    usage="required",
    description="Otherwise the storeys of the four models do not fit together.",
)

NO_PROXIES = rule(
    "ALL-03",
    "No objects without a class",
    [ids.Entity(name="IFCBUILDINGELEMENTPROXY")],
    usage="prohibited",
    instructions="Use the class of the element, for example IFCWALL.",
)

ONLY_OPENINGS_AS_PROXIES = rule(
    "ALL-04",
    "Objects without a class only ask for openings",
    [ids.Entity(name="IFCBUILDINGELEMENTPROXY")],
    [
        ids.Entity(
            name="IFCBUILDINGELEMENTPROXY",
            predefined_type="PROVISIONFORVOID",
            instructions="Draw the opening that a pipe or cable needs in a wall or slab.",
        )
    ],
    usage="optional",
    description="The structural engineer has to agree to them.",
)

RULES = {
    "architecture": [
        NO_PROXIES,
        rule(
            "ARC-01",
            "Rooms have a number, a name and an area",
            [ids.Entity(name="IFCSPACE")],
            [
                ids.Attribute(
                    name="Name",
                    value=ids.Restriction(
                        base="xs:string",
                        patterns=[r"(KG|EG|DG)\.[0-9]{2}"],
                        documentation="The storey and two digits, for example EG.03",
                    ),
                ),
                ids.Attribute(
                    name="LongName",
                    value=ids.Restriction(base="xs:string", min_length="3"),
                ),
                ids.Attribute(
                    name="LongName",
                    value="Raum",
                    cardinality="prohibited",
                    instructions="Replace the name that the program gives to new rooms.",
                ),
                ids.Property(
                    property_set="Qto_SpaceBaseQuantities",
                    name="NetFloorArea",
                    value=ids.Restriction(base="xs:double", min_exclusive="0"),
                    data_type="IFCAREAMEASURE",
                ),
                ids.PartOf(
                    entity=ids.Entity(name="IFCBUILDINGSTOREY"),
                    relation="IFCRELAGGREGATES",
                ),
            ],
            usage="required",
            description="For the living area, which the building permit needs.",
        ),
        rule(
            "ARC-02",
            "Walls say whether they carry loads",
            [one_of(WALLS)],
            [
                ids.Property(
                    property_set="Pset_WallCommon",
                    name="LoadBearing",
                    data_type="IFCBOOLEAN",
                )
            ],
            usage="required",
            description="The structural model contains only those that do.",
        ),
        rule(
            "ARC-03",
            "Windows keep the heat inside",
            [ids.Entity(name="IFCWINDOW")],
            [
                ids.Property(
                    property_set="Pset_WindowCommon",
                    name="ThermalTransmittance",
                    value=ids.Restriction(base="xs:double", max_inclusive="0.95"),
                    data_type="IFCTHERMALTRANSMITTANCEMEASURE",
                    instructions="The U-value of the whole window in W/(m²K).",
                ),
                ids.Property(
                    property_set="Pset_WindowCommon",
                    name="SecurityRating",
                    value=ids.Restriction(
                        base="xs:string", patterns=["RC ([12] N|[1-3])"]
                    ),
                    data_type="IFCLABEL",
                    cardinality="optional",
                ),
            ],
            usage="required",
            description="For the energy certificate. Only some windows resist burglars.",
        ),
        rule(
            "ARC-04",
            "Elements have a cost group",
            [one_of([*WALLS, "IFCDOOR", "IFCROOF", "IFCSLAB", "IFCWINDOW"])],
            [
                ids.Classification(
                    system="DIN 276",
                    value=ids.Restriction(base="xs:string", patterns=["3[2-6][0-9]"]),
                )
            ],
            usage="required",
            description="For the cost calculation.",
        ),
    ],
    "structure": [
        NO_PROXIES,
        rule(
            "STR-01",
            "All walls are load-bearing",
            [one_of(WALLS)],
            [
                ids.Property(
                    property_set="Pset_WallCommon",
                    name="LoadBearing",
                    value="true",
                    data_type="IFCBOOLEAN",
                )
            ],
            usage="required",
            description="The other walls are only in the architecture model.",
        ),
        rule(
            "STR-02",
            "Foundations name their concrete",
            [ids.Entity(name="IFCFOOTING")],
            [
                ids.Material(
                    value=ids.Restriction(
                        base="xs:string", patterns=["C[0-9]{2}/[0-9]{2}"]
                    ),
                    instructions="The strength class, for example C25/30.",
                )
            ],
            usage="required",
        ),
    ],
    "hvac": [
        ONLY_OPENINGS_AS_PROXIES,
        rule(
            "HVAC-01",
            "Pipes and ducts belong to a system",
            [one_of(["IFCDUCTSEGMENT", "IFCPIPESEGMENT"])],
            [
                ids.PartOf(
                    entity=ids.Entity(name="IFCDISTRIBUTIONSYSTEM"),
                    relation="IFCRELASSIGNSTOGROUP",
                )
            ],
            usage="required",
            description="To show heating, water and ventilation separately.",
        ),
    ],
    "electrical": [
        ONLY_OPENINGS_AS_PROXIES,
        rule(
            "ELE-01",
            "There are smoke detectors",
            [ids.Entity(name="IFCSENSOR", predefined_type="SMOKESENSOR")],
            usage="required",
            description="The law demands them. IDS cannot count them for each room.",
        ),
        rule(
            "ELE-02",
            "Outlets belong to a circuit",
            [ids.Entity(name="IFCOUTLET", predefined_type="POWEROUTLET")],
            [
                ids.PartOf(
                    entity=ids.Entity(name="IFCDISTRIBUTIONCIRCUIT"),
                    relation="IFCRELASSIGNSTOGROUP",
                )
            ],
            usage="required",
        ),
    ],
}
