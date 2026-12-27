"""The files of the project, and what the program prints about them."""

from collections.abc import Iterable
from pathlib import Path

import bimrails_ids as ids

OUTPUT = Path(__file__).parent / "output"


def write(name: str, document: ids.Document) -> None:
    """Writes a file. Nobody passes on a document in which something is wrong."""
    if notices := document.notices():
        reasons = "\n  ".join(map(str, notices))
        raise RuntimeError(f"{name} is not complete:\n  {reasons}")
    OUTPUT.mkdir(exist_ok=True)
    (OUTPUT / name).write_bytes(document.to_xml())
    count = len(document.specifications)
    print(f"  > {name}: {count} specifications, IDS {document.version}")


def read(name: str) -> ids.Document:
    """Reads a file that this program has written, so nothing in it is unknown."""
    document, _ = ids.Document.from_xml((OUTPUT / name).read_bytes())
    return document


def show(notices: Iterable[ids.Notice]) -> None:
    """Prints one line per notice."""
    for notice in notices:
        print(f"  ! {notice}")
