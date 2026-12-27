"""Reads, edits and writes IDS, the format of buildingSMART for information requirements.

`Document.from_xml` turns the bytes of a file into a `Document`, and `Document.to_xml` turns
it back into XML. Documents and everything in them are immutable: a change returns a new
document.

For example, to read a file and see what a person should look at::

    document = Document.from_xml(Path("walls.ids").read_bytes())
    for notice in document.notices():
        print(notice)
"""

from collections.abc import Callable, Sequence
from typing import Protocol, TypeVar

from bimrails_ids import _core
from bimrails_ids._core import *
from bimrails_ids._core import CatalogueEntry, Facet, Specification

__all__: list[str] = ["Catalogue", "Error", "Reviewer", "edit", "find_all"]
__all__ += _core.__all__
# `edit` and `find_all` below wrap them.
__all__.remove("_edit")
__all__.remove("_find_all")

P = TypeVar("P")
T = TypeVar("T")


class Error(ValueError):
    """A document cannot be read or written.

    The text names the field, or the line if the XML is damaged.
    """


class Catalogue(Protocol):
    """Offers facets for a document, such as classifications, materials and properties.

    Other packages provide it, e.g. for a dictionary of the bSDD or the standards of a company,
    and editors use it, so that every editor can work with every catalogue. The library itself
    does not call it and contains no catalogue.

    Settings such as the IFC version and the language belong to the catalogue itself. If it
    cannot be read, its methods raise an exception, and the editor has to handle it.
    """

    def search(self, text: str, /) -> Sequence[CatalogueEntry]:
        """Returns the entries that fit a text that a person has typed, the best ones first.

        The catalogue decides how many it returns. An entry needs only its name and facet here,
        if `details` adds the rest.
        """
        ...

    def details(self, entry: CatalogueEntry, /) -> CatalogueEntry:
        """Returns an entry from `search` with all that is known about it."""
        ...


class Reviewer(Protocol):
    """A check that knows more than the rules of IDS, for `Document.notices`.

    Other packages provide it, e.g. for the classes, properties and data types of IFC or the
    names that a company has agreed on. The library itself contains no reviewer.
    """

    def objection(
        self, text: str, field: str, facet: Facet, specification: Specification, /
    ) -> str | None:
        """Returns what speaks against a text in a facet, for a person.

        The result is `None` if the text is right or the reviewer does not know.

        Args:
            text: A single value, one of the values that a restriction allows, or any other
                text of the facet, also a data type, cardinality, `uri` or instruction.
            field: The field of the facet, e.g. `property_set`, or `entity.name` in a `PartOf`.
                For fields of a restriction other than its allowed values, it contains their
                names, e.g. `value.base`.
            facet: The facet with the text.
            specification: The specification with the facet. It names the versions of IFC, and
                an `Entity` in its applicability the class.
        """
        ...


def edit(within: P, kind: type[T], change: Callable[[T], T]) -> P:
    """Changes every value of one class in a document or a part of it, at any depth.

    This includes `within` itself. Inner values are changed before the values that contain
    them. For example, to add instructions to all required fire ratings::

        def explain(prop: Property) -> Property:
            if prop.name != Value.Simple("FireRating"):
                return prop
            return prop.__replace__(instructions="Use the classes of EN 13501-2.")

        def explain_required(specification: Specification) -> Specification:
            required = [edit(it, Property, explain) for it in specification.requirements]
            return specification.__replace__(requirements=required)

        document = edit(document, Specification, explain_required)

    Args:
        within: The document, or any object of the model. It is not changed.
        kind: A class of the model, e.g. `Property`.
        change: Takes a value and returns the new one.

    Raises:
        TypeError: `within` is no object of the model, `kind` is not a class of it, or
            `change` returns a value of another class.
    """
    return _core._edit(within, kind, change)


def find_all(within: object, kind: type[T]) -> tuple[T, ...]:
    """Returns all values of one class in a document or a part of it, at any depth.

    This includes `within` itself. For example, the data types that a document uses::

        {prop.data_type for prop in find_all(document, Property)}

    Args:
        within: The document, or any object of the model, e.g. a `Specification`.
        kind: A class of the model, e.g. `Property`.

    Raises:
        TypeError: `within` is no object of the model, or `kind` is not a class of it.
    """
    return _core._find_all(within, kind)
