# Tests

A client says in an IDS file what a model needs, and a checker decides by it whether a
model is accepted. These tests check that both can rely on the file: nothing in it gets lost,
its errors are found, and other programs accept the result. They cover the versions 0.9.7 and
1.0. The [documentation of the format](../../../docs/ids/README.md) explains the terms.

## Running the tests

```bash
just test  # less than a minute on four cores
just fuzz  # ten times as many documents

# A quick check of one version:
uv run pytest bindings/python --examples 10 -k 0.9.7
```

The first run downloads the official schemas from buildingsmart.org, because their licence
does not fit that of this repository. Their checksums are pinned in
[ids_schemas.py](ids_schemas.py).

Every run draws new documents, also in CI. A pull request can therefore fail because of an
error that was already there. The error is still real, so please report or fix it. The
output shows the smallest document that causes it and a line starting with
`@reproduce_failure`, which
[repeats this case](https://hypothesis.readthedocs.io/en/latest/tutorial/replaying-failures.html)
on another computer.

## Rules for new tests

- **Use Hypothesis only.** [Hypothesis](https://hypothesis.readthedocs.io) draws files
  from the official schemas and searches for one that breaks a rule. Handwritten
  examples only cover the cases that somebody thought of.
- **Test what matters to users**, in the words of the domain. A test that can only be
  explained with the code does not belong here.
- **Prefer a few tests with a wide scope** to many that check a detail.
- **Compare with the official rules**, not with our own understanding of them.

## How the documents are drawn

[ids_documents.py](ids_documents.py) follows the official schema of a version and draws valid
files, from almost empty ones to some with hundreds of elements. The prefixes of the
namespaces, white space and the order of the limits in a restriction vary. The schema allows
all of XML Schema in a restriction. The files only have the limits that IDS documents.

[ids_drafts.py](ids_drafts.py) builds documents from the classes of the library, as a program
of a user does. Some of them follow all rules. Each of the others breaks only one kind of
rule, so that no error hides another one.

## Exchanging a file

Code: [test_exchanging_a_file.py](test_exchanging_a_file.py)

### Nothing in a file is lost

A valid file has the same content after it is read and written again, and it follows the
official schema. lxml reads both files, and the test compares every element, attribute and
text. This covers UTF-8, UTF-16 and Latin-1, comments, and files with and without line breaks.

### Unknown content is reported and does no harm

The test adds up to five elements, attributes and texts that IDS does not have. The library
reads the rest as before and returns one notice for each of them. Its path leads lxml to the
right place.

### Small errors in the XML are accepted

Not every program writes correct XML. Control characters, a `&` that is not escaped and
elements in another order do not change what the library reads.

### A damaged file does no harm

A file that ends too early causes an error, and so does an unknown version such as 0.9.6. Any
other damage causes an error too, or the rest is read and can be saved.

## Checking a file

Code: [test_checking_a_file.py](test_checking_a_file.py)

### Notices find all that is wrong

There are notices exactly for the specifications and facets in which a file breaks a rule. The
official schema decides about most rules. Some are only in the documentation of IDS, e.g. that
an optional property needs a data type. [ids_rules.py](ids_rules.py) lists these with their
sources and checks them in the written file. Notices of repeated identifiers are counted
separately, because they are no errors.

The documents also contain dates, numbers, durations and regular expressions that are put
together at random, and many of these are wrong. The values have to fit the table of the IDS
documentation and libxml2, which rejects dates that do not exist. libxml2 and elementpath
decide about the regular expressions. If they disagree about one, the test does not use it.

### What XML cannot contain is an error

A control character or a usage of three words cannot be in the file. Saving such a
document causes an error that names the place, and `notices` has reported it before.

## Working on a file

Code: [test_working_on_a_file.py](test_working_on_a_file.py)

### A change applies everywhere and to nothing else

A change to all properties, values or other parts reaches every one of them, in the whole
document or only in one specification or facet, and changes nothing else. The test makes the same change in the XML and compares the files byte by byte.

### Another version has the same content

A document converted to the other version differs only in the version and in the name of
IFC 4.3. It is valid by the other schema, and converting it back restores the original.

### Documents behave like values

A copy, a pickled document and one made from its fields or its printed form are equal to the
original. A document cannot be changed in place, and `__replace__` changes only the given
field.

### Mistakes in the code raise a type error

An unknown field, a value of a wrong type and a class that is not part of the model raise a
`TypeError`.

## What is not tested

- **Whether a field has the right name.** The schemas say what is allowed, not what it means.
- **Whether a model meets the document.** The library does not check models.
- **Names of IFC**, such as classes and property sets. The library does not know them, and a
  program such as the IDS-Audit-tool has to check them.
- **Whether a `uri` is an address.** The library does not check it.
- **Restrictions beyond the documentation of IDS**, such as `xs:totalDigits`. The library
  only reports that it left them out.
- **Speed**, because tests with time limits fail at random on slow machines.
