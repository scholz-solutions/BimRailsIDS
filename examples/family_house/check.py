"""The integration test: is every file valid, and does it contain what it should?"""

import bimrails_ids as ids
import xmlschema
from files import OUTPUT, read

DESIGN = "MAX-1 MAX-2 MAX-3 MAX-4 MAX-5 LINDEN-1 LINDEN-2 BRISE-1 BRISE-2"
# Counted without the library: the version of each file, and its specifications.
EXPECTED = {
    "01-requirements.ids": ("1.0", "1 2 3 4 5 6"),
    "02-requirements-design.ids": ("1.0", "1 2 3 4 5"),
    "03-requirements-handover.ids": ("1.0", "2 6"),
    "04-ventilation.ids": ("1.0", "1 2"),
    "05-design.ids": ("1.0", DESIGN),
    "06-design-for-brise.ids": ("0.9.7", DESIGN),
}
# These are no part of a document.
OTHERS = {"Error", "Notice", "edit", "find_all"}
SCHEMA = "https://standards.buildingsmart.org/IDS/{}/ids.xsd"


def check() -> None:
    """Stops with an error if something is wrong."""
    schemas = {
        version: xmlschema.XMLSchema10(SCHEMA.format(version))
        for version in ("0.9.7", "1.0")
    }
    if {file.name for file in OUTPUT.iterdir()} != set(EXPECTED):
        raise RuntimeError("a file is missing, or there is one too many")
    for name, (version, identifiers) in EXPECTED.items():
        xml = xmlschema.XMLResource(OUTPUT / name)
        schemas[version].validate(xml)
        elements = xml.root.iterfind(".//{*}specification")
        found = [it.get("identifier") for it in elements]
        if found != identifiers.split():
            raise RuntimeError(f"{name}: contains the specifications {found}")
        document = read(name)
        if document.version != version or document.notices():
            raise RuntimeError(f"{name}: read with another version or with notices")
        if document.to_xml() != (OUTPUT / name).read_bytes():
            raise RuntimeError(f"{name}: changes when it is read and written again")
    design = read("05-design.ids")
    for name in set(ids.__all__) - OTHERS:
        if not ids.find_all(design, getattr(ids, name)):
            raise RuntimeError(f"{name}: not used")
