//! What the Rust code takes from the Python code once.

use pyo3::prelude::*;

/// The functions of `math` that `random.Random.gauss` uses, so that the results have the same bits as Python's.
pub struct Maths {
    pub cos: Py<PyAny>,
    pub sin: Py<PyAny>,
    pub log: Py<PyAny>,
    pub sqrt: Py<PyAny>,
}

/// The constants of the classes, and how the running Python adds floats.
#[pyclass(frozen, module = "oxiport_langdetect._core")]
pub struct Tables {
    pub latin1_excluded: Vec<u32>,
    pub vietnamese: Vec<u32>,
    pub marks: Vec<u32>,
    pub combined: Vec<Vec<u32>>,
    /// Whether `sum` of floats makes up for rounding errors, as it does from Python 3.12 on.
    pub is_compensated: bool,
    pub maths: Maths,
}

fn points(text: &str) -> Vec<u32> {
    text.chars().map(u32::from).collect()
}

#[pymethods]
impl Tables {
    #[new]
    fn new(
        latin1_excluded: &str,
        vietnamese: &str,
        marks: &str,
        combined: Vec<String>,
        is_compensated: bool,
        maths: (Py<PyAny>, Py<PyAny>, Py<PyAny>, Py<PyAny>),
    ) -> Self {
        let (cos, sin, log, sqrt) = maths;
        Self {
            latin1_excluded: points(latin1_excluded),
            vietnamese: points(vietnamese),
            marks: points(marks),
            combined: combined.iter().map(|text| points(text)).collect(),
            is_compensated,
            maths: Maths {
                cos,
                sin,
                log,
                sqrt,
            },
        }
    }
}
