//! The arguments of `parse`.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFrozenSet, PyInt, PyList, PySet, PyString, PyTuple, PyType};

use crate::stop::{Outcome, Stop};

/// When to do something that the original decides with `force_list` or `force_cdata`.
pub enum Force<'py> {
    /// For every element.
    Always,
    /// For no element.
    Never,
    /// For the elements that this container of plain strings has.
    Listed(Bound<'py, PyAny>),
    /// For the elements that this object of the program chooses.
    Ask(Bound<'py, PyAny>),
}

/// What makes a dictionary.
pub enum Maker<'py> {
    /// The plain `dict`.
    Dict,
    /// `collections.OrderedDict`.
    Ordered(Bound<'py, PyAny>),
}

/// The arguments of `parse` apart from the document.
pub struct Options<'py> {
    pub process_namespaces: bool,
    pub process_comments: bool,
    pub separator: char,
    pub item_depth: isize,
    pub item_callback: Option<Bound<'py, PyAny>>,
    pub xml_attribs: bool,
    pub attr_prefix: String,
    pub cdata_key: Bound<'py, PyAny>,
    pub force_cdata: Force<'py>,
    pub cdata_separator: String,
    pub postprocessor: Option<Bound<'py, PyAny>>,
    pub maker: Maker<'py>,
    pub strip_whitespace: bool,
    pub namespaces: Option<Bound<'py, PyAny>>,
    pub force_list: Force<'py>,
    pub comment_key: Bound<'py, PyAny>,
    /// Whether functions of the program get the path to an element.
    pub shows_path: bool,
    /// Whether code of the program runs while the dictionaries are built.
    pub runs_program: bool,
}

impl<'py> Options<'py> {
    /// Reads the arguments. Unusual ones are left to Python.
    pub fn read(
        process_namespaces: &Bound<'py, PyAny>,
        process_comments: &Bound<'py, PyAny>,
        given: &Bound<'py, PyDict>,
    ) -> Outcome<Self> {
        let py = given.py();
        let mut options = Self {
            process_namespaces: flag(process_namespaces)?,
            process_comments: flag(process_comments)?,
            separator: ':',
            item_depth: 0,
            item_callback: None,
            xml_attribs: true,
            attr_prefix: "@".to_owned(),
            cdata_key: intern!(py, "#text").clone().into_any(),
            force_cdata: Force::Never,
            cdata_separator: String::new(),
            postprocessor: None,
            maker: Maker::Dict,
            strip_whitespace: true,
            namespaces: None,
            force_list: Force::Never,
            comment_key: intern!(py, "#comment").clone().into_any(),
            shows_path: false,
            runs_program: false,
        };
        for (name, value) in given {
            let name = name
                .cast_exact::<PyString>()
                .map_err(|_| Stop::LeaveToPython)?;
            options.set(&name.to_cow()?, value)?;
        }
        let forces = [&options.force_list, &options.force_cdata];
        options.shows_path = options.postprocessor.is_some()
            || options.item_callback.is_some()
            || forces.iter().any(|force| matches!(force, Force::Ask(_)));
        options.runs_program = options.shows_path
            || options
                .namespaces
                .as_ref()
                .is_some_and(|known| !known.is_exact_instance_of::<PyDict>());
        Ok(options)
    }

    fn set(&mut self, name: &str, value: Bound<'py, PyAny>) -> Outcome<()> {
        match name {
            "namespace_separator" => self.separator = separator(&value)?,
            "item_depth" => {
                let depth = value
                    .cast_exact::<PyInt>()
                    .map_err(|_| Stop::LeaveToPython)?;
                self.item_depth = depth.extract().map_err(|_| Stop::LeaveToPython)?;
            }
            "item_callback" => self.item_callback = Some(value),
            "xml_attribs" => self.xml_attribs = flag(&value)?,
            "attr_prefix" => self.attr_prefix = text(&value)?,
            "cdata_key" => {
                text(&value)?;
                self.cdata_key = value;
            }
            "force_cdata" => self.force_cdata = force(value)?,
            "cdata_separator" => self.cdata_separator = text(&value)?,
            "postprocessor" if value.is_none() => self.postprocessor = None,
            "postprocessor" => self.postprocessor = Some(value),
            "dict_constructor" => self.maker = maker(value)?,
            "strip_whitespace" => self.strip_whitespace = flag(&value)?,
            "namespaces" => self.namespaces = namespaces(value)?,
            "force_list" => self.force_list = force(value)?,
            "comment_key" => {
                text(&value)?;
                self.comment_key = value;
            }
            _ => return Err(Stop::LeaveToPython),
        }
        Ok(())
    }
}

fn flag(value: &Bound<'_, PyAny>) -> Outcome<bool> {
    let is_plain = value.is_none()
        || value.is_exact_instance_of::<PyBool>()
        || value.is_exact_instance_of::<PyInt>();
    if is_plain {
        Ok(value.is_truthy()?)
    } else {
        Err(Stop::LeaveToPython)
    }
}

fn text(value: &Bound<'_, PyAny>) -> Outcome<String> {
    let text = value
        .cast_exact::<PyString>()
        .map_err(|_| Stop::LeaveToPython)?;
    let text = text.to_cow().map_err(|_| Stop::LeaveToPython)?;
    Ok(text.into_owned())
}

fn separator(value: &Bound<'_, PyAny>) -> Outcome<char> {
    let text = text(value)?;
    let mut letters = text.chars();
    match (letters.next(), letters.next()) {
        (Some(letter), None) if letter.is_ascii_graphic() => Ok(letter),
        _ => Err(Stop::LeaveToPython),
    }
}

fn force(value: Bound<'_, PyAny>) -> Outcome<Force<'_>> {
    if value.is_none() || value.is_exact_instance_of::<PyBool>() {
        Ok(if value.is_truthy()? {
            Force::Always
        } else {
            Force::Never
        })
    } else if is_plain_container(&value)? {
        Ok(Force::Listed(value))
    } else {
        Ok(Force::Ask(value))
    }
}

fn is_plain_container(value: &Bound<'_, PyAny>) -> PyResult<bool> {
    let is_container = value.is_exact_instance_of::<PyTuple>()
        || value.is_exact_instance_of::<PyList>()
        || value.is_exact_instance_of::<PySet>()
        || value.is_exact_instance_of::<PyFrozenSet>()
        || value.is_exact_instance_of::<PyDict>()
        || value.is_exact_instance_of::<PyString>();
    if !is_container {
        return Ok(false);
    }
    for item in value.try_iter()? {
        if !item?.is_exact_instance_of::<PyString>() {
            return Ok(false);
        }
    }
    Ok(true)
}

fn maker(value: Bound<'_, PyAny>) -> Outcome<Maker<'_>> {
    let py = value.py();
    if value.is(PyType::new::<PyDict>(py)) {
        return Ok(Maker::Dict);
    }
    if value.is(collections_type(py, "OrderedDict")?) {
        return Ok(Maker::Ordered(value));
    }
    Err(Stop::LeaveToPython)
}

fn namespaces(value: Bound<'_, PyAny>) -> Outcome<Option<Bound<'_, PyAny>>> {
    if value.is_none() {
        return Ok(None);
    }
    let is_plain = |short: &Bound<'_, PyAny>| {
        short.is_none()
            || short.is_exact_instance_of::<PyString>()
            || short.is_exact_instance_of::<PyInt>()
    };
    let is_known = match value.cast_exact::<PyDict>() {
        Ok(known) => known.values().iter().all(|short| is_plain(&short)),
        Err(_) => value
            .get_type()
            .is(collections_type(value.py(), "defaultdict")?),
    };
    if is_known {
        Ok(Some(value))
    } else {
        Err(Stop::LeaveToPython)
    }
}

fn collections_type<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    py.import(intern!(py, "collections"))?.getattr(name)
}
