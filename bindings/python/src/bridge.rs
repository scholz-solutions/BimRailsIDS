//! Converts the values of the model to Python and back.

use bimrails_ids::{Part, edit, find_all};
use pyo3::IntoPyObjectExt;
use pyo3::conversion::FromPyObjectOwned;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::pybacked::PyBackedStr;
use pyo3::types::{PyDict, PyString, PyTuple};

// It is defined in Python, because the stubs would not contain an exception from here.
pyo3::import_exception!(bimrails_ids, Error);

/// A type of the model with its counterpart in Python.
pub trait Bridge: Sized {
    type Object;

    fn to_python(self) -> Self::Object;
    fn from_python(value: Self::Object) -> PyResult<Self>;
}

impl Bridge for String {
    type Object = Self;

    fn to_python(self) -> Self {
        self
    }

    fn from_python(value: Self) -> PyResult<Self> {
        Ok(value)
    }
}

/// A value whose names the library defines, in Python a `str`. The type hint lists them.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Name<T>(pub T);

/// A type with such names.
pub trait Named: Copy + 'static {
    const ALL: &[Self];

    fn name(self) -> &'static str;

    #[cfg(feature = "stubs")]
    const NAMES: pyo3::inspect::PyStaticExpr;
}

/// Implements [`Named`] for an enum with these variants.
macro_rules! named {
    ($type:ident: $($variant:ident)*) => {
        impl crate::bridge::Named for $type {
            const ALL: &[Self] = &[$(Self::$variant),*];

            fn name(self) -> &'static str {
                Self::name(self)
            }

            #[cfg(feature = "stubs")]
            const NAMES: pyo3::inspect::PyStaticExpr = pyo3::type_hint_subscript!(
                pyo3::type_hint_identifier!("typing", "Literal"),
                $(pyo3::inspect::PyStaticExpr::Constant {
                    value: pyo3::inspect::PyStaticConstant::Str($type::$variant.name()),
                }),*
            );
        }
    };
}
pub(crate) use named;

impl<'py, T: Named> IntoPyObject<'py> for Name<T> {
    type Target = PyString;
    type Output = Bound<'py, PyString>;
    type Error = PyErr;
    #[cfg(feature = "stubs")]
    const OUTPUT_TYPE: pyo3::inspect::PyStaticExpr = T::NAMES;

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Self::Output> {
        Ok(PyString::new(py, self.0.name()))
    }
}

impl<T: Named> FromPyObject<'_, '_> for Name<T> {
    type Error = PyErr;
    #[cfg(feature = "stubs")]
    const INPUT_TYPE: pyo3::inspect::PyStaticExpr = T::NAMES;

    fn extract(object: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        let name: PyBackedStr = object.extract()?;
        let found = T::ALL.iter().find(|value| value.name() == &*name);
        found.map(|value| Self(*value)).ok_or_else(|| {
            let names: Vec<_> = T::ALL.iter().map(|value| value.name()).collect();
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

    fn from_python(value: Self::Object) -> PyResult<Self> {
        value.map(T::from_python).transpose()
    }
}

impl<T: Bridge> Bridge for Box<T> {
    type Object = T::Object;

    fn to_python(self) -> Self::Object {
        (*self).to_python()
    }

    fn from_python(value: Self::Object) -> PyResult<Self> {
        T::from_python(value).map(Self::new)
    }
}

impl<T: Bridge> Bridge for Vec<T> {
    type Object = Tuple<T::Object>;

    fn to_python(self) -> Self::Object {
        Tuple(self.into_iter().map(T::to_python).collect())
    }

    fn from_python(value: Self::Object) -> PyResult<Self> {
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
    pub fn or<F: Bridge<Object = T> + Clone>(self, field: &F) -> PyResult<F> {
        match self {
            Self::None => Ok(field.clone()),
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

/// The fields of an object by name.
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

/// The error for an object that is no `class` and cannot stand for one.
pub fn wrong_type(object: &Bound<'_, PyAny>, class: &str) -> PyResult<PyErr> {
    let own = object.get_type().qualname()?;
    let reason = format!("`{own}` is no `{class}`, and only a `str` can be a text or number");
    Ok(PyTypeError::new_err(reason))
}

fn part_in<'py, T: Bridge<Object: FromPyObjectOwned<'py>>>(
    object: &Bound<'py, PyAny>,
) -> PyResult<T> {
    T::from_python(object.extract().map_err(Into::into)?)
}

/// Converts an error of the library to the exception.
#[expect(clippy::needless_pass_by_value, reason = "used with `map_err`")]
pub fn error(error: bimrails_ids::Error) -> PyErr {
    Error::new_err(error.to_string())
}
