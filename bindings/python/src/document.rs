//! The methods of the class `Document` and what they return. They release the GIL, so that
//! other Python threads can run, unless they call Python themselves.

use std::cell::RefCell;
use std::ptr;

use bimrails_ids::model::{Facet, Specification};
use bimrails_ids::{Document, Notice, NoticeKind, Reviewer};
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::pybacked::PyBackedBytes;
use pyo3::types::{PyBytes, PyDict};

use crate::bridge::{Bridge, Name, Tuple, error, fields, repr};
use crate::model::PyDocument;

#[pymethods]
impl PyDocument {
    /// Reads an IDS document.
    ///
    /// Nothing is required. Elements can be in any order. Unknown elements, such as those of a
    /// vendor, and comments are ignored, and missing when the document is written again. If an
    /// element that may occur once is repeated, the first one counts. Values that IDS does not
    /// allow are kept.
    ///
    /// Errors in the XML are not repaired. Only a lone `&` in a text is accepted. Entities that a
    /// DOCTYPE defines are not supported.
    ///
    /// Args:
    ///     data: The bytes of the file, which say themselves which encoding they have.
    ///
    /// Raises:
    ///     Error: The file is truncated, is not correct XML, is not IDS or is nested too deeply, its
    ///         encoding is unknown or wrong, or its `xsi:schemaLocation` names another version
    ///         than 1.0.
    #[staticmethod]
    fn from_xml(py: Python<'_>, data: PyBackedBytes) -> PyResult<Self> {
        let document = py.detach(|| Document::from_xml(data));
        document.map(Self).map_err(error)
    }

    /// Writes the document as IDS XML, following Canonical XML 1.0, which is always in
    /// UTF-8.
    ///
    /// A document can be saved while it is still incomplete, and `from_xml` reads all of it
    /// again. `notices` says what is missing or wrong. A text that means a known value in the
    /// file is read as this value, e.g. the usage `1 unbounded` as `required`, and so is a base
    /// with spaces around it. The facets of an applicability are written in the order that XML
    /// requires: entity, part of, classification, attribute, property, material.
    ///
    /// Raises:
    ///     Error: XML cannot represent the content. This is the case for characters that
    ///         XML does not allow, such as most control characters, for an IFC version that is
    ///         empty or contains a space, and for a usage outside of IDS that is not two words.
    fn to_xml<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let text = py.detach(|| self.0.to_xml()).map_err(error)?;
        Ok(PyBytes::new(py, text.as_bytes()))
    }

    /// Returns what is missing or wrong in the document, in its order.
    ///
    /// If there are none, or only those of the kinds `repeated` and `objection`, the file from
    /// `to_xml` is valid by the schema of IDS. It also follows the rules that only the
    /// documentation of IDS has, except for those that depend on the content of IFC, e.g. on its
    /// classes and data types. A document with notices can still be edited and written, for
    /// example as a draft.
    ///
    /// Args:
    ///     reviewer: A source that knows more, e.g. the content of IFC. It is asked about each
    ///         text in a facet, except for fields that IDS does not allow there. Its objections
    ///         are of the kind `objection`. An exception of it is passed on.
    #[pyo3(signature = (reviewer = None))]
    fn notices(
        &self,
        py: Python<'_>,
        reviewer: Option<PyReviewer<'_>>,
    ) -> PyResult<Tuple<PyNotice>> {
        let notices = match reviewer {
            None => py.detach(|| self.0.notices()),
            Some(reviewer) => {
                let notices = self.0.notices_with(&reviewer);
                reviewer.error.into_inner().map_or(Ok(notices), Err)?
            }
        };
        Ok(Tuple(notices.into_iter().map(PyNotice).collect()))
    }
}

/// An object with the method of the protocol `Reviewer`.
struct PyReviewer<'py> {
    objection: Bound<'py, PyAny>,
    /// The specification of the last question. It is only copied once for all its texts.
    specification: RefCell<Option<(*const Specification, Bound<'py, PyAny>)>>,
    /// The first exception. The reviewer is not asked again after it.
    error: RefCell<Option<PyErr>>,
}

impl<'py> FromPyObject<'_, 'py> for PyReviewer<'py> {
    type Error = PyErr;
    #[cfg(feature = "stubs")]
    const INPUT_TYPE: pyo3::inspect::PyStaticExpr =
        pyo3::type_hint_identifier!("bimrails_ids", "Reviewer");

    fn extract(object: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        let Some(objection) = object.getattr_opt("objection")? else {
            let class = object.get_type().qualname()?;
            let reason = format!("`{class}` is no `Reviewer`, because it has no `objection`");
            return Err(PyTypeError::new_err(reason));
        };
        Ok(Self {
            objection,
            specification: RefCell::default(),
            error: RefCell::default(),
        })
    }
}

impl PyReviewer<'_> {
    fn ask(
        &self,
        text: &str,
        field: &str,
        facet: &Facet,
        specification: &Specification,
    ) -> PyResult<Option<String>> {
        let py = self.objection.py();
        let mut last = self.specification.borrow_mut();
        let specification = match &*last {
            Some((own, object)) if ptr::eq(*own, specification) => object.clone(),
            _ => {
                let object = specification.clone().to_python().into_bound_py_any(py)?;
                *last = Some((specification, object.clone()));
                object
            }
        };
        drop(last);
        let facet = facet.clone().to_python();
        let answer = (self.objection).call1((text, field, facet, specification))?;
        answer.extract().inspect_err(|error: &PyErr| {
            // Without the note, the error is still right.
            _ = error.add_note(py, "returned by `objection`");
        })
    }
}

impl Reviewer for PyReviewer<'_> {
    fn objection(
        &self,
        text: &str,
        field: &str,
        facet: &Facet,
        specification: &Specification,
    ) -> Option<String> {
        if self.error.borrow().is_some() {
            return None;
        }
        let answer = self.ask(text, field, facet, specification);
        answer.unwrap_or_else(|error| {
            self.error.replace(Some(error));
            None
        })
    }
}

/// Something in a document that a person should look at.
///
/// `Document.notices` says with it what is missing or wrong.
#[pyclass(frozen, eq, hash, name = "Notice", module = "bimrails_ids")]
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PyNotice(Notice);

/// The fields of a notice.
const FIELDS: [&str; 3] = ["path", "kind", "text"];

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
    /// start at 0.
    #[getter]
    fn path(&self) -> &str {
        &self.0.path
    }

    /// What it is about.
    ///
    /// - `missing`: IDS requires the field
    /// - `malformed`: the value is not written as it has to be, e.g. a date as
    ///   `31.12.2026`
    /// - `not allowed`: IDS does not allow the value here
    /// - `repeated`: another part has the same identifier. The file is valid, but programs may
    ///   confuse them.
    /// - `objection`: a `Reviewer` objects to the value. The file is valid.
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
