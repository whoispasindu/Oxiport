//! Arrays, with the groups in which the original keeps values and the white space around them.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

use super::{Builder, Made};
use crate::stop::Stop;
use crate::tree::{Element, Trivia};

/// `_ArrayItemGroup`.
#[derive(Default)]
struct Group<'py> {
    value: Option<Bound<'py, PyAny>>,
    /// Whether the value is one of the array, and not only there for a comma.
    is_real: bool,
    indent: Option<Bound<'py, PyAny>>,
    comma: Option<Bound<'py, PyAny>>,
    comment: Option<Bound<'py, PyAny>>,
}

impl<'py> Builder<'_, 'py> {
    /// `Array.__init__`.
    pub(super) fn array(
        &mut self,
        elements: &[Element<'_>],
        trivia: Bound<'py, PyAny>,
    ) -> Made<'py> {
        let py = self.py;
        let made = self.blank(&self.library.new_list, &self.library.array)?;
        let list = made.cast::<PyList>().map_err(PyErr::from)?;
        let (groups, places) = (PyList::empty(py), PyDict::new(py));
        for group in self.groups(elements)? {
            if group.is_real {
                places.set_item(list.len(), groups.len())?;
                list.append(&group.value)?;
            }
            groups.append(self.group(group)?)?;
        }
        made.setattr(intern!(py, "_trivia"), trivia)?;
        made.setattr(intern!(py, "_index_map"), places)?;
        made.setattr(intern!(py, "_value"), groups)?;
        made.setattr(intern!(py, "_multiline"), false)?;
        Ok(made)
    }

    /// `Array._group_values`.
    fn groups(&mut self, elements: &[Element<'_>]) -> Result<Vec<Group<'py>>, Stop> {
        let mut groups = Vec::new();
        let mut group = Group::default();
        let mut is_full = false;
        for element in elements {
            self.watch.step(self.py)?;
            match element {
                Element::Space(text) if is_full || !text.contains(',') => {
                    groups.push(std::mem::take(&mut group));
                    group.indent = Some(self.space(text)?);
                    is_full = false;
                }
                Element::Space(text) => {
                    self.fill(&mut group)?;
                    group.comma = Some(self.space(text)?);
                }
                Element::Comment(trivia) => {
                    self.fill(&mut group)?;
                    group.comment = Some(self.comment(trivia)?);
                    is_full = true;
                }
                Element::Value(value) => {
                    if group.value.is_some() {
                        groups.push(std::mem::take(&mut group));
                    }
                    group.value = Some(self.value(value)?);
                    group.is_real = true;
                }
            }
        }
        groups.push(group);
        groups.retain(|group| group.value.is_some() || group.indent.is_some());
        Ok(groups)
    }

    /// Puts a `Null` where there is no value.
    fn fill(&self, group: &mut Group<'py>) -> Result<(), Stop> {
        if group.value.is_none() {
            let trivia = Trivia {
                trail: "",
                ..Trivia::default()
            };
            let null = self.blank(&self.library.new_object, &self.library.null)?;
            null.setattr(intern!(self.py, "_trivia"), self.trivia(&trivia)?)?;
            group.value = Some(null);
        }
        Ok(())
    }

    fn group(&self, group: Group<'py>) -> PyResult<Bound<'py, PyAny>> {
        let py = self.py;
        let made = self.blank(&self.library.new_object, &self.library.group)?;
        made.setattr(intern!(py, "value"), group.value)?;
        made.setattr(intern!(py, "indent"), group.indent)?;
        made.setattr(intern!(py, "comma"), group.comma)?;
        made.setattr(intern!(py, "comment"), group.comment)?;
        Ok(made)
    }
}
