"""The official schemas of IDS.

Their licence does not fit that of this repository. The first run downloads them and
compares them with pinned checksums.
"""

import hashlib
import urllib.request
from pathlib import Path
from typing import Any, Literal, NamedTuple, TypeAlias

import pytest
import xmlschema
from lxml import etree

IDS = "http://standards.buildingsmart.org/IDS"
XS = "http://www.w3.org/2001/XMLSchema"
XSI = "http://www.w3.org/2001/XMLSchema-instance"

Version: TypeAlias = Literal["0.9.7", "1.0"]

# The checksum of the schema of each version.
VERSIONS: dict[Version, str] = {
    "0.9.7": "5ee42f80617ccaa98a8ca6ddfa262914744e1da77d5dd1618738f68dbb6a7aa4",
    "1.0": "8975dc18bd18f08a345a430a22bf317a54d94671b7db01400042fa43b6c0d1f3",
}
each_version = pytest.mark.parametrize("version", VERSIONS)

# The schemas that those of IDS import. The package xmlschema contains them.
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


def download_schemas(folder: Path) -> None:
    """Downloads the schemas that are not in `folder` yet."""
    for version, sha256 in VERSIONS.items():
        path = folder / f"{sha256}.xsd"
        if path.exists():
            continue
        url = f"{IDS.replace('http:', 'https:')}/{version}/ids.xsd"
        xsd = _download(url)
        if hashlib.sha256(xsd).hexdigest() != sha256:
            msg = f"{url} has changed: unexpected checksum"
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
    """The XSD of a version, which decides what is valid."""

    root: Any  # an `XsdElement`, whose annotations do not know lxml
    validator: etree.XMLSchema

    def errors(self, xml: bytes) -> dict[str, str]:
        """Why the XML is not valid, by the path of the element."""
        self.validator.validate(etree.fromstring(xml))
        return {str(it.path): it.message for it in self.validator.error_log}


class Schemas:
    """Loads each schema when it is first needed."""

    def __init__(self, folder: Path) -> None:
        self._folder = folder
        self._loaded: dict[str, Schema] = {}

    def load(self, version: Version) -> Schema:
        """The schema of a version."""
        if version not in self._loaded:
            path = self._folder / f"{VERSIONS[version]}.xsd"
            parser = etree.XMLParser()
            parser.resolvers.add(_Imported())
            root = xmlschema.XMLSchema10(path).elements["ids"]
            validator = etree.XMLSchema(etree.parse(path, parser))
            self._loaded[version] = Schema(root, validator)
        return self._loaded[version]
