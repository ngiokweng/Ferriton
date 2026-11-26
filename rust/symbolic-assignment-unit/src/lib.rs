//! Python bindings for `symbolic_assignment_lifetime.py`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

#![allow(clippy::too_many_arguments)]

use pyo3::prelude::*;

pub mod port;

fn error(message: String) -> PyErr {
    use pyo3::exceptions as e;
    let (kind, text) = message.split_once(": ").unwrap_or(("", message.as_str()));
    let text = text.to_string();
    match kind {
        "TypeError" => e::PyTypeError::new_err(text),
        "KeyError" => e::PyKeyError::new_err(text),
        "IndexError" => e::PyIndexError::new_err(text),
        "OverflowError" => e::PyOverflowError::new_err(text),
        "ZeroDivisionError" => e::PyZeroDivisionError::new_err(text),
        "AttributeError" => e::PyAttributeError::new_err(text),
        "RuntimeError" => e::PyRuntimeError::new_err(text),
        "NotImplementedError" => e::PyNotImplementedError::new_err(text),
        "LookupError" => e::PyLookupError::new_err(text),
        "ArithmeticError" => e::PyArithmeticError::new_err(text),
        "UnicodeError" => e::PyUnicodeError::new_err(text),
        "ValueError" => e::PyValueError::new_err(text),
        _ => e::PyValueError::new_err(message),
    }
}

fn scenario_inner(request: String) -> Result<String, String> {
    let out = port::scenario(request)?;
    Ok(out)
}

/// `scenario`.
#[pyfunction]
#[pyo3(name = "scenario", signature = (request))]
fn scenario(request: String) -> PyResult<String> {
    scenario_inner(request).map_err(error)
}

fn complete_inner(request: String) -> Result<String, String> {
    let out = port::complete(request)?;
    Ok(out)
}

/// `complete`.
#[pyfunction]
#[pyo3(name = "complete", signature = (request))]
fn complete(request: String) -> PyResult<String> {
    complete_inner(request).map_err(error)
}

fn lifetime_inner(request: String) -> Result<String, String> {
    let out = port::lifetime(request)?;
    Ok(out)
}

/// `lifetime`.
#[pyfunction]
#[pyo3(name = "lifetime", signature = (request))]
fn lifetime(request: String) -> PyResult<String> {
    lifetime_inner(request).map_err(error)
}

#[pymodule]
#[pyo3(name = "_native")]
fn native_module(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(scenario, m)?)?;
    m.add_function(wrap_pyfunction!(complete, m)?)?;
    m.add_function(wrap_pyfunction!(lifetime, m)?)?;
    Ok(())
}
