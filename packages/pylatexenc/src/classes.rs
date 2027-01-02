//! The Python classes and field tuples used to build nodes.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyString, PyTuple};

use crate::guard::Guard;
use crate::specs::Specs;
use crate::state;

const NODES: &[(&str, &[&str], &[&str])] = &[
    ("LatexCharsNode", &["chars"], &[]),
    ("LatexGroupNode", &["nodelist", "delimiters"], &[]),
    ("LatexCommentNode", &["comment", "comment_post_space"], &[]),
    (
        "LatexMacroNode",
        &["macroname", "nodeargd", "macro_post_space"],
        &["nodeoptarg", "nodeargs"],
    ),
    (
        "LatexEnvironmentNode",
        &["environmentname", "nodelist", "nodeargd"],
        &["envname", "optargs", "args"],
    ),
    ("LatexSpecialsNode", &["specials_chars", "nodeargd"], &[]),
    (
        "LatexMathNode",
        &["displaytype", "nodelist", "delimiters"],
        &[],
    ),
];

#[derive(Clone, Copy, Debug)]
pub enum Class {
    Chars,
    Group,
    Comment,
    Macro,
    Environment,
    Specials,
    Math,
}

#[derive(Debug)]
pub struct Layout {
    pub class: Py<PyAny>,
    pub fields: Py<PyTuple>,
    pub redundant: Py<PyTuple>,
}

#[derive(Debug)]
pub struct Classes {
    pub layouts: Vec<Layout>,
    pub walker: Py<PyAny>,
    pub state: Py<PyAny>,
    pub state_fields: Py<PyTuple>,
    pub parsed: Py<PyAny>,
    pub verbatim: Py<PyAny>,
    pub object_new: Py<PyAny>,
}

impl Classes {
    pub fn new(walker: &Bound<'_, PyAny>, specs: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = walker.py();
        let mut layouts = Vec::with_capacity(NODES.len());
        for &(name, fields, redundant) in NODES {
            let base = ["pos", "len"].into_iter().chain(fields.iter().copied());
            let fields = PyTuple::new(
                py,
                base.clone()
                    .map(|f| PyString::intern(py, f))
                    .collect::<Vec<_>>(),
            )?;
            let redundant = if redundant.is_empty() {
                fields.clone()
            } else {
                let all = base.chain(redundant.iter().copied());
                PyTuple::new(py, all.map(|f| PyString::intern(py, f)).collect::<Vec<_>>())?
            };
            layouts.push(Layout {
                class: walker.getattr(PyString::intern(py, name))?.unbind(),
                fields: fields.unbind(),
                redundant: redundant.unbind(),
            });
        }
        Ok(Self {
            layouts,
            walker: walker.getattr(pyo3::intern!(py, "LatexWalker"))?.unbind(),
            state: walker.getattr(pyo3::intern!(py, "ParsingState"))?.unbind(),
            state_fields: PyTuple::new(py, state::FIELDS.iter().map(|f| PyString::intern(py, f)))?
                .unbind(),
            parsed: specs
                .getattr(pyo3::intern!(py, "ParsedMacroArgs"))?
                .unbind(),
            verbatim: specs
                .getattr(pyo3::intern!(py, "ParsedVerbatimArgs"))?
                .unbind(),
            object_new: py
                .get_type::<PyAny>()
                .getattr(pyo3::intern!(py, "__new__"))?
                .unbind(),
        })
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        for obj in [
            &self.walker,
            &self.state,
            &self.parsed,
            &self.verbatim,
            &self.object_new,
        ] {
            visit.call(obj)?;
        }
        visit.call(&self.state_fields)?;
        for layout in &self.layouts {
            visit.call(&layout.class)?;
            visit.call(&layout.fields)?;
            visit.call(&layout.redundant)?;
        }
        Ok(())
    }

    pub fn guard<'py>(
        &self,
        specs: &Specs,
        walker: &Bound<'py, PyAny>,
        macrospec: &Bound<'py, PyAny>,
        same: &Bound<'py, PyAny>,
    ) -> PyResult<Guard> {
        let py = walker.py();
        let lexical = walker.getattr(pyo3::intern!(py, "re"))?;
        let parsers = macrospec.getattr(pyo3::intern!(py, "_argparsers"))?;
        let mut owners: Vec<(Bound<'_, PyAny>, &[&str])> = vec![
            (
                walker.clone(),
                &[
                    "LatexWalker",
                    "LatexToken",
                    "LatexNode",
                    "ParsingState",
                    "macrospec",
                    "re",
                    "_PushPropOverride",
                    "LatexCharsNode",
                    "LatexGroupNode",
                    "LatexCommentNode",
                    "LatexMacroNode",
                    "LatexEnvironmentNode",
                    "LatexSpecialsNode",
                    "LatexMathNode",
                    "LatexWalkerEndOfStream",
                    "LatexWalkerParseError",
                ],
            ),
            (
                macrospec.clone(),
                &[
                    "LatexContextDb",
                    "MacroSpec",
                    "EnvironmentSpec",
                    "SpecialsSpec",
                    "MacroStandardArgsParser",
                    "VerbatimArgsParser",
                    "ParsedMacroArgs",
                    "ParsedVerbatimArgs",
                ],
            ),
            (
                parsers,
                &["ParsedMacroArgs", "ParsedVerbatimArgs", "_basestring"],
            ),
            (lexical, &["match", "compile", "_compile"]),
            (
                self.walker.bind(py).clone(),
                &[
                    "get_latex_nodes",
                    "get_token",
                    "make_node",
                    "make_parsing_state",
                    "_mknodeposlen",
                    "get_latex_expression",
                    "get_latex_braced_group",
                    "get_latex_environment",
                    "get_latex_maybe_optional_arg",
                    "_args_failed_before",
                ],
            ),
            (
                self.state.bind(py).clone(),
                &[
                    "__init__",
                    "get_fields",
                    "sub_context",
                    "_set_fields",
                    "_sanitize",
                ],
            ),
            (
                walker.getattr(pyo3::intern!(py, "LatexNode"))?,
                &["__init__"],
            ),
            (
                walker.getattr(pyo3::intern!(py, "LatexToken"))?,
                &["__init__"],
            ),
            (
                walker.getattr(pyo3::intern!(py, "_PushPropOverride"))?,
                &["__init__", "__enter__", "__exit__"],
            ),
            (
                self.parsed.bind(py).clone(),
                &["__init__", "_get_legacy_attribs"],
            ),
            (self.verbatim.bind(py).clone(), &["__init__"]),
            (
                specs.context.bind(py).clone(),
                &[
                    "get_macro_spec",
                    "get_environment_spec",
                    "test_for_specials",
                ],
            ),
        ];
        for spec in specs.objects().into_iter().skip(1) {
            owners.push((spec.bind(py).clone(), &["__init__", "parse_args"]));
        }
        for layout in &self.layouts {
            owners.push((layout.class.bind(py).clone(), &["__init__"]));
        }
        Guard::new(same, &owners)
    }
}
