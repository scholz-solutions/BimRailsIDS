# BimRailsIDS

Read, edit and write IDS files in Python and Rust.

[IDS](https://github.com/buildingSMART/IDS/blob/development/Documentation/UserManual/README.md)
(Information Delivery Specification) is the format of buildingSMART for requirements on
the information in IFC models. IFC is the open format for building models. An IDS file can say, for
example, that every wall needs a fire rating. BimRailsIDS supports the versions 0.9.7 and 1.0
([other versions](https://github.com/scholz-solutions/BimRailsIDS/blob/main/docs/ids/README.md#versions)).

It can:

- read files, also with mistakes, and say what it could not read
- find and change specifications, requirements and values at any depth
- write files, also unfinished ones
- list what is missing or wrong in a document
- convert files between the two versions

It does not check IFC models, and it does not know the classes, properties and data types of IFC. It
therefore does not notice a misspelt class such as `IFCWAL`. Use these programs for that:

| Program | Purpose |
| --- | --- |
| [IDS-Audit-tool](https://github.com/buildingSMART/IDS-Audit-tool) of buildingSMART | checks an IDS file, also against the IFC schemas ([how](https://github.com/scholz-solutions/BimRailsIDS/blob/main/docs/guide.md#check-a-file-with-the-ids-audit-tool)) |
| [IfcTester](https://docs.ifcopenshell.org/ifctester.html) of IfcOpenShell | checks an IFC model against an IDS file; it can also write IDS files |

## Installation

There is no release yet, so both packages are built from source. This requires
[Rust](https://rustup.rs) 1.88 or later. The Python package needs Python 3.11 or later:

```bash
pip install "git+https://github.com/scholz-solutions/BimRailsIDS#subdirectory=bindings/python"
```

For Rust, add the crate to `Cargo.toml`:

```toml
[dependencies]
bimrails-ids = { git = "https://github.com/scholz-solutions/BimRailsIDS" }
```

## Usage

This example requires a fire rating for all walls and writes the file:

```python
from pathlib import Path

import bimrails_ids as ids

walls = ids.Specification(
    name="Fire rating of walls",
    ifc_versions=["IFC4X3_ADD2"],
    applicability=[ids.Entity(name="IFCWALL")],
    requirements=[
        ids.Property(
            property_set="Pset_WallCommon", name="FireRating", data_type="IFCLABEL"
        )
    ],
)
document = ids.Document(info=ids.Info(title="Fire safety"), specifications=[walls])
for notice in document.notices():
    print(notice)  # nothing here, because the document is complete
Path("fire.ids").write_bytes(document.to_xml())
```

The same types serve in Rust. This program reads the file and lists the names of its specifications:

```rust
use std::error::Error;
use std::fs;

use bimrails_ids::Document;

fn main() -> Result<(), Box<dyn Error>> {
    let (document, ignored) = Document::from_xml(fs::read("fire.ids")?)?;
    for specification in &document.specifications {
        println!("{}", specification.name.as_deref().unwrap_or("no name"));
    }
    for notice in ignored.iter().chain(&document.notices()) {
        println!("{notice}");
    }
    Ok(())
}
```

`ignored` lists the content of the file that is not part of IDS and therefore missing in the
document.

## Documentation

- [User guide](https://github.com/scholz-solutions/BimRailsIDS/blob/main/docs/guide.md): the functions with examples, also for Rust
- [Python API](https://github.com/scholz-solutions/BimRailsIDS/blob/main/bindings/python/python/bimrails_ids/_core.pyi): all classes with
  their types; `edit`, `find_all` and `Error` are in
  [`__init__.py`](https://github.com/scholz-solutions/BimRailsIDS/blob/main/bindings/python/python/bimrails_ids/__init__.py)
- [Model](https://github.com/scholz-solutions/BimRailsIDS/blob/main/docs/model/README.md): diagram of the types and their relations
- [IDS](https://github.com/scholz-solutions/BimRailsIDS/blob/main/docs/ids/README.md): what the standard is for, its versions, structure and rules
- [The requirements of Max Mustermann](https://github.com/scholz-solutions/BimRailsIDS/blob/main/examples/family_house/README.md):
  requirements for a family house from several parties, as a Python program
- [Architecture](https://github.com/scholz-solutions/BimRailsIDS/blob/main/docs/architecture.md): how the code is organised

## Other libraries

There is another Rust crate, [`openbim-ids`](https://docs.rs/openbim-ids). By its documentation, it
reads and writes IDS 1.0 and can check a document against the IFC schemas, with a feature that depends
on crates under the AGPL. We have not tested it.

## Contributing

[CONTRIBUTING.md](https://github.com/scholz-solutions/BimRailsIDS/blob/main/CONTRIBUTING.md) explains the development setup and the rules for
tests. Please report security problems as described in the
[security policy](https://github.com/scholz-solutions/BimRailsIDS/blob/main/.github/SECURITY.md).
Everyone who takes part follows the [code of conduct](https://github.com/scholz-solutions/BimRailsIDS/blob/main/.github/CODE_OF_CONDUCT.md). The
[accessibility statement](https://github.com/scholz-solutions/BimRailsIDS/blob/main/.github/ACCESSIBILITY.md) lists known barriers and says how to
report others.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/scholz-solutions/BimRailsIDS/blob/main/LICENSE-APACHE) or
  <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](https://github.com/scholz-solutions/BimRailsIDS/blob/main/LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.

The IDS schema and its documentation are copyrighted by buildingSMART International Ltd.
([license](https://github.com/buildingSMART/IDS/blob/development/LICENSE.md)). They are not part of the
library and not covered by its license.
