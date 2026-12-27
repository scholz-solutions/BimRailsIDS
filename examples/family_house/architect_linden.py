"""Linden, the architect: collects the requirements of all parties in one file."""

from pathlib import Path

import bimrails_ids as ids
import files

RECEIVED = Path(__file__).parent / "ventilation_brise.ids"


def repair_ventilation() -> None:
    """Brise plans the ventilation and sends its own requirements. Its program is old and
    writes IDS 0.9.7 with several mistakes. Linden repairs the file and converts it to 1.0.
    """
    document, ignored = ids.Document.from_xml(RECEIVED.read_bytes())
    files.show([*ignored, *document.notices()])

    document = ids.edit(document, ids.Entity, in_upper_case)
    document = ids.edit(document, ids.Restriction, with_decimal_points)
    document = ids.edit(document, ids.Property, with_data_type)
    repaired = document.__replace__(
        version="1.0", info=document.info.__replace__(date="2027-05-03")
    )
    files.write("04-ventilation.ids", repaired)


def in_upper_case(entity: ids.Entity) -> ids.Entity:
    """IDS writes `IfcWall` as `IFCWALL`."""
    match entity.name:
        case ids.Value.Simple(name):
            return entity.__replace__(name=name.upper())
        case _:
            return entity


def with_decimal_points(restriction: ids.Restriction) -> ids.Restriction:
    """A German program wrote `0,004` instead of `0.004`."""
    low, high = restriction.min_inclusive, restriction.max_inclusive
    return restriction.__replace__(
        min_inclusive=low and low.replace(",", "."),
        max_inclusive=high and high.replace(",", "."),
    )


def with_data_type(prop: ids.Property) -> ids.Property:
    """The library does not know the types of IFC, so Linden has looked it up."""
    if prop.name == ids.Value.Simple("AirFlowRate"):
        return prop.__replace__(data_type="IFCVOLUMETRICFLOWRATEMEASURE")
    return prop


def merge() -> None:
    """The modellers should get a single file. Linden adds the requirements of the office to
    those of Max and Brise. All three count from 1, so the identifiers get a prefix.
    """
    design = files.read("02-requirements-design.ids")
    parts = {
        "MAX": design.specifications,
        "LINDEN": OFFICE,
        "BRISE": files.read("04-ventilation.ids").specifications,
    }
    together = [it for part in parts.values() for it in part]
    files.show(design.__replace__(specifications=together).notices())

    info = design.info.__replace__(
        title="Requirements for the design model",
        author="office@linden.example.com",
        date="2027-05-10",
    )
    specifications = [
        it.__replace__(identifier=f"{party}-{it.identifier}")
        for party, part in parts.items()
        for it in part
    ]
    merged = ids.Document(info=info, specifications=specifications)
    files.write("05-design.ids", merged)


def list_properties() -> None:
    """The modellers want to know which properties they have to enter."""
    for specification in files.read("05-design.ids").specifications:
        for facet in specification.requirements:
            for prop in ids.find_all(facet, ids.Property):
                name = f"{prop.property_set.value}.{prop.name.value}"
                print(f"  - {specification.identifier}: {name} ({prop.data_type})")


def convert_for_brise() -> None:
    """The program of Brise cannot read IDS 1.0, so Brise gets the same content as 0.9.7."""
    document = files.read("05-design.ids")
    files.write("06-design-for-brise.ids", document.__replace__(version="0.9.7"))


OFFICE = [
    ids.Specification(
        identifier="1",
        name="No objects without a class",
        ifc_versions=["IFC4X3_ADD2"],
        usage="prohibited",
        applicability=[ids.Entity(name="IFCBUILDINGELEMENTPROXY")],
        instructions="Use the class of the element, for example IFCWALL.",
    ),
    ids.Specification(
        identifier="2",
        name="Windows lose little heat",
        ifc_versions=["IFC4X3_ADD2"],
        usage="optional",
        applicability=[
            ids.Entity(name="IFCWINDOW"),
            ids.PartOf(
                entity=ids.Entity(name="IFCBUILDINGSTOREY"),
                relation="IFCRELCONTAINEDINSPATIALSTRUCTURE",
            ),
        ],
        requirements=[
            ids.Property(
                property_set="Pset_WindowCommon",
                name="ThermalTransmittance",
                value=ids.Restriction(base="xs:double", max_inclusive="0.95"),
                data_type="IFCTHERMALTRANSMITTANCEMEASURE",
                instructions="The U-value of the whole window in W/(m²K).",
            )
        ],
    ),
]
