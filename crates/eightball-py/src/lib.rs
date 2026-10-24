//! Native module behind the `eightball` Python package. It exposes the same operations as the
//! MCP server (one implementation, so the two interfaces cannot drift); the Python layer in
//! `python/eightball/` turns the JSON into friendly objects.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

fn parse(args: &str) -> PyResult<serde_json::Value> {
    serde_json::from_str(args).map_err(|e| PyValueError::new_err(format!("bad arguments: {e}")))
}

/// Run an 8ball operation (an MCP tool name) with JSON arguments; returns JSON.
#[pyfunction]
fn call(py: Python<'_>, tool: &str, args: &str) -> PyResult<String> {
    let a = parse(args)?;
    let tool = tool.to_string();
    // Release the GIL: simulations and optimizations can take a while and use all cores.
    py.detach(move || eightball_mcp::call(&tool, &a))
        .map(|v| v.to_string())
        .map_err(PyValueError::new_err)
}

/// Per-trial values of every output and assumption, as JSON.
#[pyfunction]
fn trial_values(py: Python<'_>, args: &str) -> PyResult<String> {
    let a = parse(args)?;
    py.detach(move || eightball_mcp::trial_values(&a))
        .map(|v| v.to_string())
        .map_err(PyValueError::new_err)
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
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
