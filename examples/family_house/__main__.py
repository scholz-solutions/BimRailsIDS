"""Writes the IDS files for the house and checks them with the schema of buildingSMART."""

from pathlib import Path

import bimrails_ids as ids
import xmlschema
from house import CLASSES, document_for

OUTPUT = Path(__file__).parent / "output"
SCHEMA = "https://standards.buildingsmart.org/IDS/1.0/ids.xsd"
# These are no part of a document.
OTHERS = {"Catalogue", "CatalogueEntry", "Error", "Notice", "Reviewer"}
OTHERS |= {"edit", "find_all"}


def main() -> None:
    schema = xmlschema.XMLSchema10(SCHEMA)
    documents = {model: document_for(model) for model in CLASSES}
    OUTPUT.mkdir(exist_ok=True)
    for model, document in documents.items():
        if notices := document.notices():
            raise RuntimeError(f"{model}: {'; '.join(map(str, notices))}")
        path = OUTPUT / f"{model}.ids"
        path.write_bytes(document.to_xml())
        schema.validate(path)
        if ids.Document.from_xml(path.read_bytes()) != document:
            raise RuntimeError(f"{model}: has another content after reading it")
        print(f"\n{path.name}")
        for specification in document.specifications:
            print(f"  {specification.usage:<10}  {specification.name}")

    for name in set(ids.__all__) - OTHERS:
        if not any(ids.find_all(it, getattr(ids, name)) for it in documents.values()):
            raise RuntimeError(f"{name}: not used")


if __name__ == "__main__":
    main()
