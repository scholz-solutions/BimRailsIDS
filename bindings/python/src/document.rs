//! The methods of the class `Document` and what they return. They release the GIL, so that
//! other Python threads can run.

use bimrails_ids::{Document, Notice, NoticeKind};
use pyo3::prelude::*;
use pyo3::pybacked::PyBackedBytes;
use pyo3::types::{PyBytes, PyDict};

use crate::bridge::{Bridge, Name, Tuple, error, fields, repr};
use crate::model::PyDocument;

#[pymethods]
impl PyDocument {
    /// Reads an IDS document of any version.
    ///
    /// Nothing is required, and elements can be in any order. Values that IDS does not allow
    /// are kept.
    ///
    /// The version is the one in `xsi:schemaLocation`. A file that names none is read as 1.0.
    ///
    /// Errors in the XML are accepted if the content is still clear, e.g. control characters,
    /// which are dropped, or a `&` that is not escaped. Entities that a DOCTYPE defines are
    /// not resolved: `&name;` stays as it is.
    ///
    /// Args:
    ///     data: The bytes of the file, which say themselves which encoding they have.
    ///
    /// Returns:
    ///     The document, and a notice of the kind `ignored` for all content of the file that is
    ///     missing in it, such as the elements of a vendor. There is none for comments,
    ///     processing instructions, a DOCTYPE, text outside of the root element and characters
    ///     that XML forbids.
    ///
    /// Raises:
    ///     Error: The file is truncated, is not XML, is not IDS or is nested too deeply, its
    ///         encoding is unknown or wrong, or it names another version, such as the draft
    ///         0.9.6.
    #[staticmethod]
    fn from_xml(py: Python<'_>, data: PyBackedBytes) -> PyResult<(Self, Tuple<PyNotice>)> {
        let result = py.detach(|| Document::from_xml(data));
        let (document, ignored) = result.map_err(error)?;
        Ok((document.to_python(), PyNotice::all(ignored)))
    }

    /// Writes the document as IDS XML in its version, following Canonical XML 1.0, which is
    /// always in UTF-8.
    ///
    /// A document can be saved while it is still incomplete, and `from_xml` reads all of it
    /// again. `notices` says what is missing or wrong. A text that means a known value in the
    /// file is read as this value, e.g. the usage `1 unbounded` as `required`. The facets of an applicability are
    /// written in the order that XML requires: entity, part of, classification, attribute,
    /// property, material.
    ///
    /// Raises:
    ///     Error: XML cannot represent the content. This is the case for control characters,
    ///         for an IFC version that is empty or contains a space, and for a usage outside of
    ///         IDS that is not two words.
    fn to_xml<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let text = py.detach(|| self.0.to_xml()).map_err(error)?;
        Ok(PyBytes::new(py, text.as_bytes()))
    }

    /// Returns what is missing or wrong in the document, in its order.
    ///
    /// If there are none, or only those of the kind `repeated`, the file from `to_xml` is valid
    /// by the schema of IDS, if each `uri` is an address, which the library does not check. It
    /// also follows the rules that only the documentation of IDS has,
    /// as far as they can be checked without knowledge of IFC. A document with notices can
    /// still be edited and written, for example as a draft.
    ///
    /// The library does not check whether the classes, attributes, property sets and data
    /// types exist in IFC, and whether a value fits the data type of its property. The
    /// IDS-Audit-tool of buildingSMART does this for a file.
    fn notices(&self, py: Python<'_>) -> Tuple<PyNotice> {
        PyNotice::all(py.detach(|| self.0.notices()))
    }
}

/// Something in a document that a person should look at.
///
/// `Document.from_xml` says with it what it left out, and `Document.notices` what is missing
/// or wrong.
#[pyclass(frozen, eq, hash, name = "Notice", module = "bimrails_ids")]
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PyNotice(Notice);

/// The fields of a notice.
const FIELDS: [&str; 3] = ["path", "kind", "text"];

impl PyNotice {
    fn all(notices: Vec<Notice>) -> Tuple<Self> {
        Tuple(notices.into_iter().map(Self).collect())
    }
}

#[pymethods]
impl PyNotice {
    #[new]
    #[pyo3(signature = (*, path, kind, text))]
    fn new(path: String, kind: Name<NoticeKind>, text: String) -> Self {
        let kind = kind.0;
        Self(Notice { path, kind, text })
    }

    fn __getnewargs_ex__<'py>(slf: &Bound<'py, Self>) -> PyResult<((), Bound<'py, PyDict>)> {
        Ok(((), fields(slf.as_any(), &FIELDS)?))
    }

    /// The path of the field, e.g. `specifications[0].requirements[1].data_type`. Indices
    /// start at 0. For the kind `ignored` it is the path in the file, e.g. `ids/info/license`.
    #[getter]
    fn path(&self) -> &str {
        &self.0.path
    }

    /// What it is about.
    ///
    /// - `missing`: IDS requires the field
    /// - `malformed`: the value is not written as it has to be, e.g. a number with a comma
    /// - `not allowed`: IDS does not allow the value here
    /// - `repeated`: another part has the same identifier. The file is valid, but programs may
    ///   confuse them.
    /// - `ignored`: the file contains something that is missing in the document, because it is
    ///   unknown at this place, repeated or empty. Only `Document.from_xml` returns this kind.
    #[getter]
    fn kind(&self) -> Name<NoticeKind> {
        Name(self.0.kind)
    }

    /// The notice for a person, e.g. `must be a date such as 2026-12-31`.
    #[getter]
    fn text(&self) -> &str {
        &self.0.text
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }

    fn __copy__(slf: Py<Self>) -> Py<Self> {
        slf
    }

    fn __deepcopy__(slf: Py<Self>, _memo: &Bound<'_, PyAny>) -> Py<Self> {
        slf
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        repr(slf.as_any(), &FIELDS)
    }
}
