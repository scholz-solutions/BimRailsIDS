# Tests

A client says in an IDS file what a model needs, and a checker uses it to decide
whether a model is accepted. These tests check that both can rely on the file: nothing in it gets lost,
its errors are found, and the result follows the official schema. The [documentation of the format](../../../docs/ids/README.md) explains the terms.

## Running the tests

```bash
just test  # less than a minute on four cores
just fuzz  # ten times as many documents

# A quick check:
uv run pytest bindings/python --examples 10
```

The first run downloads the official schema from buildingsmart.org, because its licence
does not fit that of this repository. Its checksum is pinned in
[ids_schema.py](ids_schema.py).

Every run draws new documents, also in CI. A pull request can therefore fail because of an
error that was already there. The error is still real, so please report or fix it. The
output shows the smallest document that causes it and a line starting with
`@reproduce_failure`, which
[repeats this case](https://hypothesis.readthedocs.io/en/latest/tutorial/replaying-failures.html)
on another computer.

## Rules for new tests

- **Use Hypothesis only.** [Hypothesis](https://hypothesis.readthedocs.io) draws files
  and documents, and searches for one that breaks a rule. Handwritten
  examples only cover the cases that somebody thought of.
- **Test what matters to users**, in the words of the domain. A test that can only be
  explained with the code does not belong here.
- **Prefer a few tests with a wide scope** to many that check a detail.
- **Compare with the official rules**, not with our own understanding of them.

## How the documents are drawn

[ids_documents.py](ids_documents.py) follows the official schema and draws valid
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

### Unknown content does no harm

The test adds up to five elements, attributes and texts that IDS does not have. The library
ignores them and reads the rest as before. Of a repeated element, it reads the first one, and
of an explanation with markup, all words.

### Small errors in the XML are accepted

Elements in another order do not change what the library reads. The XML parser also accepts
a lone `&` in a text, `--` in a comment and text after the end.

### A damaged file does no harm

A file that ends too early causes an error, and so does another version such as 0.9.7. The
library does not repair XML: it passes on the errors of the XML parser. Elements that are
nested too deeply are an error, because Python cannot catch a stack overflow. Any other damage
causes an error too, or the rest is read and can be saved.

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
decide about the regular expressions, and libxml2 and xmlschema about minima that are above
the maximum. If they disagree about one, the test does not use it.

### A long pattern does no harm

`notices` reports a wrong pattern with thousands of open brackets instead of ending the program.

### A reviewer is asked about every value

An invented reviewer is passed to `notices` and gets each value and attribute of a facet in the file exactly
once, with its field, facet and specification. lxml reads the values from the file. The
objections are added to the other notices, and their paths lead to the text, field and facet that
the reviewer was asked about. If it raises an exception, so does `notices`.

### What XML cannot contain is an error

A control character or a usage of three words cannot be in the file. Saving such a
document causes an error that names the place, and `notices` has reported it before.

## Working on a file

Code: [test_working_on_a_file.py](test_working_on_a_file.py)

### A change applies everywhere and to nothing else

A change to all properties, values or other parts reaches every one of them, in the whole
document or only in one specification or facet, and changes nothing else. The test makes the same change in the XML and compares the files byte by byte.

### Documents behave like values

A copy, a pickled document and one made from its fields or its printed form are equal to the
original. The same is true for notices and the entries of a catalogue. A document cannot be changed
in place, and `__replace__` changes only the given field.

### Mistakes in the code raise a type error

An unknown field, a value of a wrong type and a class that is not part of the model raise a
`TypeError`.

## What is not tested

- **Whether a field has the right name.** The schema says what is allowed, not what it means.
- **Whether a model meets the document.** The library does not check models.
- **Names of IFC**, such as classes and property sets. The library does not know them. A
  reviewer or a program such as the IDS-Audit-tool has to check them.
- **Catalogues.** The library defines the methods but does not call them.
- **The kinds and the order of the notices**, except for `missing`, `repeated` and `objection`.
- **Speed**, because tests with time limits fail at random on slow machines.
