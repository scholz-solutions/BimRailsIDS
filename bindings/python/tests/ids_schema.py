"""The official schema of IDS.

Its licence does not fit that of this repository. The first run downloads it and compares it
with a pinned checksum.
"""

import hashlib
import urllib.request
from pathlib import Path
from typing import Any, NamedTuple

import xmlschema
from lxml import etree

IDS = "http://standards.buildingsmart.org/IDS"
XS = "http://www.w3.org/2001/XMLSchema"
XSI = "http://www.w3.org/2001/XMLSchema-instance"

URL = f"{IDS.replace('http:', 'https:')}/1.0/ids.xsd"
SHA256 = "8975dc18bd18f08a345a430a22bf317a54d94671b7db01400042fa43b6c0d1f3"

# The schemas that it imports. The package xmlschema contains them.
IMPORTED = {
    "http://www.w3.org/2001/xml.xsd": "XML/xml.xsd",
    "http://www.w3.org/2001/XMLSchema.xsd": "XSD_1.0/XMLSchema.xsd",
}


def _download(url: str) -> bytes:
    attempts = 3
    for attempt in range(1, attempts + 1):
        try:
            with urllib.request.urlopen(url, timeout=60) as response:
                return response.read()
        except OSError:  # no connection, or it was too slow
            if attempt == attempts:
                raise
    raise AssertionError


def download_schema(folder: Path) -> None:
    """Downloads the schema if it is not in `folder` yet."""
    path = folder / f"{SHA256}.xsd"
    if path.exists():
        return
    xsd = _download(URL)
    if hashlib.sha256(xsd).hexdigest() != SHA256:
        msg = f"{URL} has changed: unexpected checksum"
        raise ValueError(msg)
    path.write_bytes(xsd)


class _Imported(etree.Resolver):
    """Gives libxml2 the imported schemas without a connection to the internet."""

    def resolve(self, url: str | None, public_id: str | None, context: Any, /) -> Any:
        if path := IMPORTED.get(url or ""):
            folder = Path(xmlschema.__file__).parent / "schemas"
            return self.resolve_filename(str(folder / path), context)
        # libxml2 rejects the real schema of the attributes such as `xsi:type`, and
        # does not need it.
        return self.resolve_empty(context) if url == XSI else None


class Schema(NamedTuple):
    """The XSD, which decides what is valid."""

    root: Any  # an `XsdElement`, whose annotations do not know lxml
    validator: etree.XMLSchema

    def errors(self, xml: bytes) -> dict[str, str]:
        """Why the XML is not valid, by the path of the element."""
        self.validator.validate(etree.fromstring(xml))
        return {str(it.path): it.message for it in self.validator.error_log}


def load_schema(folder: Path) -> Schema:
    """The schema that was downloaded into `folder`."""
    path = folder / f"{SHA256}.xsd"
    parser = etree.XMLParser()
    parser.resolvers.add(_Imported())
    root = xmlschema.XMLSchema10(path).elements["ids"]
    return Schema(root, etree.XMLSchema(etree.parse(path, parser)))
