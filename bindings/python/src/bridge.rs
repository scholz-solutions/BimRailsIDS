//! Converts the values of the model to Python and back.

use bimrails_ids::{NoticeKind, Part, edit, find_all};
use pyo3::IntoPyObjectExt;
use pyo3::conversion::FromPyObjectOwned;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::pybacked::PyBackedStr;
use pyo3::types::{PyDict, PyString, PyTuple};

use crate::model::KINDS;
#[cfg(feature = "stubs")]
use crate::model::KINDS_HINT;

// It is defined in Python, because the stubs would not contain an exception from here.
pyo3::import_exception!(bimrails_ids, Error);

/// A type of the model with its counterpart in Python.
pub trait Bridge: Sized {
    type Object;

    fn to_python(self) -> Self::Object;
    fn from_python(value: Self::Object) -> Self;
}

impl Bridge for String {
    type Object = Self;

    fn to_python(self) -> Self {
        self
    }

    fn from_python(value: Self) -> Self {
        value
    }
}

impl Bridge for NoticeKind {
    type Object = Kind;

    fn to_python(self) -> Kind {
        Kind(self)
    }

    fn from_python(value: Kind) -> Self {
        value.0
    }
}

/// The kind of a notice, in Python a `str` with its name. The type hint lists the names.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Kind(NoticeKind);

impl<'py> IntoPyObject<'py> for Kind {
    type Target = PyString;
    type Output = Bound<'py, PyString>;
    type Error = PyErr;
    #[cfg(feature = "stubs")]
    const OUTPUT_TYPE: pyo3::inspect::PyStaticExpr = KINDS_HINT;

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Self::Output> {
        Ok(PyString::new(py, self.0.as_str()))
    }
}

impl FromPyObject<'_, '_> for Kind {
    type Error = PyErr;
    #[cfg(feature = "stubs")]
    const INPUT_TYPE: pyo3::inspect::PyStaticExpr = KINDS_HINT;

    fn extract(object: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        let name: PyBackedStr = object.extract()?;
        let found = KINDS.iter().find(|kind| kind.as_str() == &*name);
        found.map(|kind| Self(*kind)).ok_or_else(|| {
            let names: Vec<_> = KINDS.iter().map(|kind| kind.as_str()).collect();
            let names = names.join("`, `");
            PyValueError::new_err(format!("`{}` must be one of `{names}`", &*name))
        })
    }
}

impl<T: Bridge> Bridge for Option<T> {
    type Object = Option<T::Object>;

    fn to_python(self) -> Self::Object {
        self.map(T::to_python)
    }

    fn from_python(value: Self::Object) -> Self {
        value.map(T::from_python)
    }
}

impl<T: Bridge> Bridge for Box<T> {
    type Object = T::Object;

    fn to_python(self) -> Self::Object {
        (*self).to_python()
    }

    fn from_python(value: Self::Object) -> Self {
        Self::new(T::from_python(value))
    }
}

impl<T: Bridge> Bridge for Vec<T> {
    type Object = Tuple<T::Object>;

    fn to_python(self) -> Self::Object {
        Tuple(self.into_iter().map(T::to_python).collect())
    }

    fn from_python(value: Self::Object) -> Self {
        value.0.into_iter().map(T::from_python).collect()
    }
}

/// A list of the model, which is a `tuple` in Python. A `list` would be a copy,
/// and changing it would have no effect on the document.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Tuple<T>(pub Vec<T>);

impl<'py, T: IntoPyObject<'py>> IntoPyObject<'py> for Tuple<T> {
    type Target = PyTuple;
    type Output = Bound<'py, PyTuple>;
    type Error = PyErr;
    #[cfg(feature = "stubs")]
    const OUTPUT_TYPE: pyo3::inspect::PyStaticExpr = pyo3::type_hint_subscript!(
        <PyTuple as pyo3::PyTypeInfo>::TYPE_HINT,
        T::OUTPUT_TYPE,
        pyo3::inspect::PyStaticExpr::Constant {
            value: pyo3::inspect::PyStaticConstant::Ellipsis,
        }
    );

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Self::Output> {
        PyTuple::new(py, self.0)
    }
}

impl<'py, T: FromPyObjectOwned<'py>> FromPyObject<'_, 'py> for Tuple<T> {
    type Error = PyErr;
    #[cfg(feature = "stubs")]
    const INPUT_TYPE: pyo3::inspect::PyStaticExpr = pyo3::type_hint_subscript!(
        pyo3::type_hint_identifier!("collections.abc", "Sequence"),
        <T as FromPyObject<'_, '_>>::INPUT_TYPE
    );

    fn extract(object: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        // A `str` is a sequence too, so type checkers accept it.
        if object.is_instance_of::<PyString>() {
            let reason = "expected several values, e.g. a list, and not a `str`";
            return Err(PyTypeError::new_err(reason));
        }
        object.extract().map(Self)
    }
}

/// A parameter of `__replace__`.
pub enum Replacement<T> {
    /// It was not given.
    None,
    Value(T),
}

impl<T> Replacement<T> {
    /// The value, or else a copy of that of the field.
    pub fn or<F: Bridge<Object = T> + Clone>(self, field: &F) -> F {
        match self {
            Self::None => field.clone(),
            Self::Value(value) => F::from_python(value),
        }
    }
}

impl<'py, T: FromPyObjectOwned<'py>> FromPyObject<'_, 'py> for Replacement<T> {
    type Error = PyErr;
    #[cfg(feature = "stubs")]
    const INPUT_TYPE: pyo3::inspect::PyStaticExpr = <T as FromPyObject<'_, '_>>::INPUT_TYPE;

    fn extract(object: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        object.extract().map(Self::Value).map_err(Into::into)
    }
}

pub fn fields<'py>(object: &Bound<'py, PyAny>, names: &[&str]) -> PyResult<Bound<'py, PyDict>> {
    let fields = PyDict::new(object.py());
    for name in names {
        fields.set_item(name, object.getattr(*name)?)?;
    }
    Ok(fields)
}

/// The call that creates the object, without the fields that have no value. Of a long
/// list it says only the length, so that a document can be printed.
pub fn repr(object: &Bound<'_, PyAny>, names: &[&str]) -> PyResult<String> {
    let mut arguments = Vec::new();
    for (name, value) in fields(object, names)? {
        let value = match value.cast::<PyTuple>() {
            Ok(values) if values.is_empty() => continue,
            Ok(values) if values.len() > 6 => format!("<{} values>", values.len()),
            _ if value.is_none() => continue,
            _ => value.repr()?.to_string(),
        };
        arguments.push(format!("{name}={value}"));
    }
    let class = object.get_type().qualname()?;
    Ok(format!("{class}({})", arguments.join(", ")))
}

/// The functions of the module that work with one type of the model.
pub struct Functions<'py> {
    /// Replaces the values of this type in a part by the results of a Python function.
    pub edit: fn(&mut dyn Part, &Bound<'py, PyAny>) -> PyResult<()>,
    /// The values of this type in a part.
    pub find_all: fn(Python<'py>, &dyn Part) -> PyResult<Bound<'py, PyTuple>>,
    /// The part in an object of this type.
    pub part: fn(&Bound<'py, PyAny>) -> PyResult<Box<dyn Part>>,
    /// Changes a copy of an object of this type.
    pub changed: fn(&Bound<'py, PyAny>, &Change<'_>) -> PyResult<Py<PyAny>>,
}

type Change<'a> = dyn Fn(&mut dyn Part) -> PyResult<()> + 'a;

impl<'py> Functions<'py> {
    pub fn of<T>() -> Self
    where
        T: Part + Clone + Bridge<Object: IntoPyObject<'py> + FromPyObjectOwned<'py>>,
    {
        Self {
            edit: |within, change| {
                let mut result = Ok(());
                edit(within, |value: &mut T| {
                    // Nothing is changed after the first exception.
                    if result.is_ok() {
                        result = change
                            .call1((value.clone().to_python(),))
                            .and_then(|new| {
                                let part = part_in(&new);
                                part.inspect_err(|error| {
                                    let note = "returned by `change`";
                                    // Without the note, the error is still right.
                                    _ = error.add_note(new.py(), note);
                                })
                            })
                            .map(|new| *value = new);
                    }
                });
                result
            },
            find_all: |py, within| {
                let found = find_all::<T>(within).into_iter();
                let found: Vec<_> = found.map(|value| value.clone().to_python()).collect();
                PyTuple::new(py, found)
            },
            part: |object| Ok(Box::new(part_in::<T>(object)?)),
            changed: |object, change| {
                let mut part: T = part_in(object)?;
                change(&mut part)?;
                part.to_python().into_py_any(object.py())
            },
        }
    }
}

/// The error for an object that is not of one of these types.
pub fn wrong_type(object: &Bound<'_, PyAny>, types: &[&str]) -> PyResult<PyErr> {
    let own = object.get_type().qualname()?;
    let types = types.join("`, `");
    Ok(PyTypeError::new_err(format!(
        "`{own}` is none of `{types}`"
    )))
}

fn part_in<'py, T: Bridge<Object: FromPyObjectOwned<'py>>>(
    object: &Bound<'py, PyAny>,
) -> PyResult<T> {
    object.extract().map(T::from_python).map_err(Into::into)
}

#[expect(clippy::needless_pass_by_value, reason = "used with `map_err`")]
pub fn error(error: bimrails_ids::Error) -> PyErr {
    Error::new_err(error.to_string())
}
