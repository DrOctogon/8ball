//! Native module behind the `eightball` Python package. It exposes the same operations as the
//! MCP server (one implementation, so the two interfaces cannot drift); the Python layer in
//! `python/eightball/` turns the JSON into friendly objects.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

fn parse(args: &str) -> PyResult<serde_json::Value> {
    serde_json::from_str(args).map_err(|e| PyValueError::new_err(format!("bad arguments: {e}")))
}

/// Run an 8ball operation (an MCP tool name) with JSON arguments; returns JSON. `passphrase`
/// opens encrypted (`.age`) files instead of `EIGHTBALL_PASSPHRASE` or the OS keychain.
#[pyfunction]
#[pyo3(signature = (tool, args, passphrase=None))]
fn call(py: Python<'_>, tool: &str, args: &str, passphrase: Option<String>) -> PyResult<String> {
    let a = parse(args)?;
    let tool = tool.to_string();
    // Release the GIL: simulations and optimizations can take a while and use all cores.
    py.detach(move || {
        eightball_crypt::with_passphrase(passphrase.as_deref(), || eightball_mcp::call(&tool, &a))
    })
    .map(|v| v.to_string())
    .map_err(PyValueError::new_err)
}

/// Per-trial values of every output and assumption, as JSON.
#[pyfunction]
#[pyo3(signature = (args, passphrase=None))]
fn trial_values(py: Python<'_>, args: &str, passphrase: Option<String>) -> PyResult<String> {
    let a = parse(args)?;
    py.detach(move || {
        eightball_crypt::with_passphrase(passphrase.as_deref(), || eightball_mcp::trial_values(&a))
    })
    .map(|v| v.to_string())
    .map_err(PyValueError::new_err)
}

/// Text of a model file, decrypted in memory when it is encrypted (`.age`).
#[pyfunction]
#[pyo3(signature = (path, passphrase=None))]
fn read_text(path: &str, passphrase: Option<String>) -> PyResult<String> {
    eightball_crypt::with_passphrase(passphrase.as_deref(), || {
        eightball_crypt::read_to_string(std::path::Path::new(path))
    })
    .map_err(|e| PyValueError::new_err(format!("cannot read {path}: {e}")))
}

/// Write a model file, encrypting it when the path ends in `.age`.
#[pyfunction]
#[pyo3(signature = (path, text, passphrase=None))]
fn write_text(path: &str, text: &str, passphrase: Option<String>) -> PyResult<()> {
    eightball_crypt::with_passphrase(passphrase.as_deref(), || {
        eightball_crypt::write(std::path::Path::new(path), text)
    })
    .map_err(|e| PyValueError::new_err(format!("cannot write {path}: {e}")))
}

/// The operation catalog (MCP tool descriptions with input schemas), as JSON.
#[pyfunction]
fn tools() -> String {
    serde_json::Value::Array(eightball_mcp::tools()).to_string()
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(call, m)?)?;
    m.add_function(wrap_pyfunction!(trial_values, m)?)?;
    m.add_function(wrap_pyfunction!(tools, m)?)?;
    m.add_function(wrap_pyfunction!(read_text, m)?)?;
    m.add_function(wrap_pyfunction!(write_text, m)?)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
