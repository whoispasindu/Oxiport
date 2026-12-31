//! The Python bindings the two paths repeat.

use pyo3::prelude::*;

use crate::guard::Guard;
use crate::names::{Kind, Names};

type Owner<'py> = (Bound<'py, PyAny>, &'static [&'static str]);

/// A guard for each native path.
#[derive(Debug)]
pub struct Guards {
    pub add: Guard,
    pub schema: Guard,
}

impl Guards {
    pub fn new<'py>(
        names: &Names,
        same: &Bound<'py, PyAny>,
        node: &Bound<'py, PyAny>,
        strategies: &Bound<'py, PyAny>,
        array: &Bound<'py, PyAny>,
        base: &Bound<'py, PyAny>,
        objects: &Bound<'py, PyAny>,
    ) -> PyResult<Self> {
        let py = same.py();
        let class = |kind| names.class(py, kind).clone().into_any();
        let strategy = strategies.getattr(pyo3::intern!(py, "SchemaStrategy"))?;
        let typed = strategies.getattr(pyo3::intern!(py, "TypedSchemaStrategy"))?;
        let array = array.getattr(pyo3::intern!(py, "BaseArray"))?;
        let common: [Owner<'py>; 2] = [
            (
                node.clone(),
                &["SchemaNode", "BASIC_SCHEMA_STRATEGIES", "Typeless"],
            ),
            (
                names.node.bind(py).clone().into_any(),
                &[
                    "__init__",
                    "add_object",
                    "to_schema",
                    "__len__",
                    "STRATEGIES",
                    "_get_strategy_for_object",
                    "_get_strategy_for_",
                ],
            ),
        ];
        let enum_class = strategies.getattr(pyo3::intern!(py, "Enum"))?;
        let add = add_owners(&class, &strategy, &typed, &array, enum_class, objects);
        let schema = schema_owners(&class, strategy, typed, array, base);
        Ok(Self {
            add: Guard::new(same, &[common.as_slice(), &add].concat())?,
            schema: Guard::new(same, &[common.as_slice(), &schema].concat())?,
        })
    }
}

fn add_owners<'py>(
    class: &impl Fn(Kind) -> Bound<'py, PyAny>,
    strategy: &Bound<'py, PyAny>,
    typed: &Bound<'py, PyAny>,
    array: &Bound<'py, PyAny>,
    enum_class: Bound<'py, PyAny>,
    objects: &Bound<'py, PyAny>,
) -> [Owner<'py>; 12] {
    [
        (objects.clone(), &["defaultdict"]),
        (strategy.clone(), &["__init__", "add_object"]),
        (typed.clone(), &["match_object"]),
        (class(Kind::Null), &["PYTHON_TYPE"]),
        (class(Kind::Boolean), &["PYTHON_TYPE"]),
        (class(Kind::String), &["PYTHON_TYPE"]),
        (
            class(Kind::Number),
            &["__init__", "PYTHON_TYPES", "match_object", "add_object"],
        ),
        (array.clone(), &["match_object"]),
        (class(Kind::List), &["__init__", "add_object"]),
        (
            class(Kind::Object),
            &[
                "__init__",
                "match_object",
                "add_object",
                "_matching_pattern",
            ],
        ),
        (class(Kind::Tuple), &[]),
        (enum_class, &["match_object"]),
    ]
}

fn schema_owners<'py>(
    class: &impl Fn(Kind) -> Bound<'py, PyAny>,
    strategy: Bound<'py, PyAny>,
    typed: Bound<'py, PyAny>,
    array: Bound<'py, PyAny>,
    base: &Bound<'py, PyAny>,
) -> [Owner<'py>; 12] {
    [
        (base.clone(), &["copy"]),
        (strategy, &["to_schema"]),
        (typed, &["to_schema"]),
        (class(Kind::Null), &["JS_TYPE"]),
        (class(Kind::Boolean), &["JS_TYPE"]),
        (class(Kind::String), &["JS_TYPE"]),
        (class(Kind::Number), &["to_schema"]),
        (array, &["to_schema"]),
        (class(Kind::List), &["items_to_schema"]),
        (class(Kind::Tuple), &["items_to_schema"]),
        (class(Kind::Typeless), &[]),
        (class(Kind::Object), &["to_schema", "_properties_to_schema"]),
    ]
}
