//! What Python can call.

use std::sync::Arc;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyList, PySlice, PyString};

use crate::build::Builder;
use crate::config::{Config, Configs, Role, Templates};
use crate::guard::{Guard, Modules};
use crate::instance::{Instance, Parts, Types};
use crate::scan::find::Fuzzy;
use crate::scan::{Candidate, Hit, Matcher, Name, Validator, merge};
use crate::stop::{Found, Stop, finish};

/// From how many characters on other threads may run while Rust reads a text.
const LONG: usize = 20_000;
/// From how many characters on Python must not keep the text a second time, as UTF-8.
const BIG: usize = 1000;
/// How much of a longer text `pretest` reads first, because the original stops at the first link.
const HEAD: usize = 4096;
/// How many objects are made between two looks for Ctrl+C.
const SIGNALS: usize = 1024;

/// The classes and patterns of the library.
#[pyclass(frozen, module = "oxiport_linkify_it._core")]
#[derive(Debug)]
pub struct Library {
    guard: Guard,
    parts: Parts,
    configs: Configs,
    /// `Match`, and `object.__new__` to make one.
    class: Py<PyAny>,
    new: Py<PyAny>,
}

/// An exact `str` and its characters.
struct Text<'py> {
    string: Bound<'py, PyString>,
    chars: Vec<char>,
}

fn read<'py>(text: &Bound<'py, PyAny>) -> Found<Text<'py>> {
    let string = text.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    Ok(Text {
        string: string.clone(),
        chars: characters(string)?,
    })
}

/// The characters of a text. A text too large for a copy is for the original code.
fn characters(string: &Bound<'_, PyString>) -> Found<Vec<char>> {
    let length = string.len()?;
    let mut chars = Vec::new();
    chars.try_reserve_exact(length).map_err(|_| Stop::NotMine)?;
    if length < BIG {
        chars.extend(string.to_cow().map_err(|_| Stop::NotMine)?.chars());
    } else {
        let bytes = string.encode_utf8().map_err(|_| Stop::NotMine)?;
        let text = std::str::from_utf8(bytes.as_bytes()).map_err(|_| Stop::NotMine)?;
        chars.extend(text.chars());
    }
    Ok(chars)
}

/// The first `most` characters of a text, so that a long rest costs nothing.
fn read_head<'py>(string: &Bound<'py, PyString>, most: usize) -> Found<Text<'py>> {
    let py = string.py();
    let head = if string.len()? > most {
        let slice = PySlice::new(py, 0, isize::try_from(most).map_err(|_| Stop::NotMine)?, 1);
        let head = string.get_item(slice)?;
        head.cast_into_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?
    } else {
        string.clone()
    };
    Ok(Text {
        string: string.clone(),
        chars: characters(&head)?,
    })
}

/// Runs `work`, and lets other threads run if the text is long.
fn run<T: Send>(py: Python<'_>, length: usize, work: impl FnOnce() -> T + Send) -> T {
    if length < LONG {
        work()
    } else {
        py.detach(work)
    }
}

/// Whether `pretest` finds something. If `is_whole` is not set, more text follows.
fn has_link(chars: &[char], config: &Config, is_whole: bool) -> Found<bool> {
    if chars.contains(&'@') {
        return Ok(true);
    }
    let mut matcher = Matcher::new(chars, &config.rules);
    Ok(matcher.next_hit(0)?.is_some() || matcher.has_host(is_whole)?)
}

/// The options that say which patterns a call uses.
#[derive(Clone, Copy)]
struct Wanted {
    link: Option<bool>,
    email: bool,
}

impl Wanted {
    fn read(instance: &Instance<'_, '_>) -> Found<Self> {
        let py = instance.me.py();
        let link = instance.option(pyo3::intern!(py, "fuzzy_link"))?
            && instance.compiled(pyo3::intern!(py, "http:"))?.is_some();
        let link = if link {
            Some(instance.option(pyo3::intern!(py, "fuzzy_ip"))?)
        } else {
            None
        };
        let email = instance.option(pyo3::intern!(py, "fuzzy_email"))?
            && instance.compiled(pyo3::intern!(py, "mailto:"))?.is_some();
        Ok(Self { link, email })
    }

    fn roles(self) -> Vec<Role> {
        let mut roles = vec![Role::SchemaTest, Role::SchemaSearch];
        if let Some(ip) = self.link {
            roles.push(if ip { Role::Link } else { Role::LinkNoIp });
            roles.push(Role::HostTest);
        }
        if self.email {
            roles.push(Role::Email);
        }
        roles
    }
}

impl Library {
    /// The validator for a hit. Without a rule for the prefix there is none.
    fn validator<'py>(
        &self,
        instance: &Instance<'_, 'py>,
        chars: &[char],
        hit: Hit,
    ) -> Found<Option<Validator>> {
        let py = instance.me.py();
        let written = chars.get(hit.name..hit.end).ok_or(Stop::NotMine)?;
        let lower: String = written.iter().flat_map(|c| c.to_lowercase()).collect();
        let Some(entry) = instance.compiled(&PyString::new(py, &lower))? else {
            return Ok(None);
        };
        let kind = instance.kind(&entry)?;
        let dash = instance.compile(kind, &self.configs)?;
        Ok(Some(Validator { kind, dash }))
    }

    fn open<'l, 'py>(&'l self, me: &Bound<'py, PyAny>) -> Found<(Instance<'l, 'py>, bool)> {
        self.guard.check_scan(me.py())?;
        let instance = Instance::new(me, &self.parts)?;
        let own_normalize = instance.has_own_normalize()?;
        Ok((instance, own_normalize))
    }

    fn pretest_found(&self, me: &Bound<'_, PyAny>, text: &Bound<'_, PyAny>) -> Found<bool> {
        let py = me.py();
        self.guard.check_quick(py)?;
        let instance = Instance::new(me, &self.parts)?;
        let config = self.configs.find(&instance.re()?, &[Role::Pretest])?;
        let string = text.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
        if string.len()? > HEAD && has_link(&read_head(string, HEAD)?.chars, &config, false)? {
            return Ok(true);
        }
        let text = read(text)?;
        run(py, text.chars.len(), || {
            has_link(&text.chars, &config, true)
        })
    }

    fn test_found(&self, me: &Bound<'_, PyAny>, text: &Bound<'_, PyAny>) -> Found<bool> {
        let py = me.py();
        let (instance, _) = self.open(me)?;
        let text = read(text)?;
        if text.chars.is_empty() {
            return Ok(false);
        }
        let wanted = Wanted::read(&instance)?;
        let config = self.configs.find(&instance.re()?, &wanted.roles())?;
        let mut matcher = Matcher::new(&text.chars, &config.rules);
        let mut from = 0;
        while let Some(hit) = matcher.next_hit(from)? {
            from = hit.end;
            if let Some(validator) = self.validator(&instance, &text.chars, hit)?
                && matcher.validate(validator, hit.end) > 0
            {
                return Ok(true);
            }
        }
        run(py, text.chars.len(), move || {
            if let Some(ip) = wanted.link
                && matcher.has_host(true)?
                && matcher.next_fuzzy(Fuzzy::Link { ip }, 0)?.is_some()
            {
                return Ok(true);
            }
            Ok(wanted.email
                && text_has_at(&matcher)
                && matcher.next_fuzzy(Fuzzy::Email, 0)?.is_some())
        })
    }

    fn match_found<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        text: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyList>> {
        let py = me.py();
        let (instance, own_normalize) = self.open(me)?;
        let text = read(text)?;
        if text.chars.is_empty() {
            return Ok(PyList::empty(py));
        }
        let wanted = Wanted::read(&instance)?;
        let config = self.configs.find(&instance.re()?, &wanted.roles())?;
        let mut matcher = Matcher::new(&text.chars, &config.rules);
        let length = text.chars.len();
        let hits = run(py, length, || matcher.hits())?;
        let mut checked = Vec::with_capacity(hits.len());
        for hit in hits {
            matcher.watch.step()?;
            if let Some(validator) = self.validator(&instance, &text.chars, hit)? {
                checked.push((hit, validator));
            }
        }
        let found = run(py, length, move || collect(&mut matcher, &checked, wanted))?;
        let made = PyList::empty(py);
        if found.is_empty() {
            return Ok(made);
        }
        let mut builder = self.builder(&instance, &text, own_normalize)?;
        for candidate in found {
            if made.len() % SIGNALS == SIGNALS - 1 {
                py.check_signals()?;
            }
            made.append(builder.make(candidate)?)?;
        }
        Ok(made)
    }

    /// The match of `schema_at_start`. It reads only as much of the text as that needs.
    fn hit_at_start(
        &self,
        me: &Bound<'_, PyAny>,
        string: &Bound<'_, PyString>,
    ) -> Found<Option<(Arc<Config>, Hit)>> {
        self.guard.check_quick(me.py())?;
        let re = Instance::new(me, &self.parts)?.re()?;
        let config = self.configs.find(&re, &[Role::SchemaAtStart])?;
        let longest = config.rules.schemas.iter().map(Vec::len).max();
        let head = read_head(string, longest.unwrap_or_default() + 2)?;
        let hit = Matcher::new(&head.chars, &config.rules).hit_at_start();
        Ok(hit.map(|hit| (config, hit)))
    }

    fn start_found<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        text: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyAny>> {
        let py = me.py();
        let string = text.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
        let nothing = PyBool::new(py, false).to_owned().into_any();
        if string.len()? == 0 {
            return Ok(nothing);
        }
        let Some((config, hit)) = self.hit_at_start(me, string)? else {
            return Ok(nothing);
        };
        let (instance, own_normalize) = self.open(me)?;
        let text = read_head(string, hit.end + Matcher::MOST + 1)?;
        let Some(validator) = self.validator(&instance, &text.chars, hit)? else {
            return Ok(nothing);
        };
        let length = Matcher::new(&text.chars, &config.rules).validate(validator, hit.end);
        if length == 0 {
            return Ok(nothing);
        }
        let candidate = Candidate {
            name: Name::Found(hit.name, hit.end),
            index: hit.name,
            last: hit.end + length,
        };
        self.builder(&instance, &text, own_normalize)?
            .make(candidate)
    }

    fn builder<'a, 'l, 'py>(
        &'a self,
        instance: &'a Instance<'l, 'py>,
        text: &'a Text<'py>,
        own_normalize: bool,
    ) -> Found<Builder<'a, 'l, 'py>> {
        let py = instance.me.py();
        Ok(Builder {
            instance,
            text: &text.string,
            chars: &text.chars,
            new: self.new.bind(py),
            class: self.class.bind(py),
            is_here: !own_normalize && self.guard.can_make(py)?,
        })
    }
}

fn text_has_at(matcher: &Matcher<'_>) -> bool {
    matcher.text().contains(&'@')
}

/// The three lists of `match`, merged.
fn collect(
    matcher: &mut Matcher<'_>,
    hits: &[(Hit, Validator)],
    wanted: Wanted,
) -> Found<Vec<Candidate>> {
    let mut schemed = Vec::new();
    for &(hit, validator) in hits {
        matcher.watch.step()?;
        let length = matcher.validate(validator, hit.end);
        if length > 0 {
            schemed.push(Candidate {
                name: Name::Found(hit.name, hit.end),
                index: hit.name,
                last: hit.end + length,
            });
        }
    }
    let mut links = Vec::new();
    if let Some(ip) = wanted.link {
        links = all(matcher, Fuzzy::Link { ip }, Name::None)?;
    }
    let mut emails = Vec::new();
    if wanted.email && text_has_at(matcher) {
        emails = all(matcher, Fuzzy::Email, Name::Mail)?;
    }
    Ok(merge([&schemed, &emails, &links]))
}

/// `re.finditer` for a pattern without a schema.
fn all(matcher: &mut Matcher<'_>, fuzzy: Fuzzy, name: Name) -> Found<Vec<Candidate>> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some((index, last)) = matcher.next_fuzzy(fuzzy, from)? {
        found.push(Candidate { name, index, last });
        from = last;
    }
    Ok(found)
}

#[pymethods]
impl Library {
    /// `modules` are the names in `main.py` and in `re`, `LinkifyIt`, `Match` and `_Candidate`.
    #[new]
    fn new(
        main: &Bound<'_, PyAny>,
        re: &Bound<'_, PyAny>,
        templates: [Templates; 2],
        types: Types<'_>,
        is_same: &Bound<'_, PyAny>,
        new: Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let py = main.py();
        let linkify = main.get_item("LinkifyIt")?;
        let class = main.get_item("Match")?;
        let modules = Modules {
            main,
            linkify: &linkify.getattr("__dict__")?,
            candidate: &main.get_item("_Candidate")?.getattr("__dict__")?,
            found: &class.getattr("__dict__")?,
            re,
        };
        Ok(Self {
            guard: Guard::new(&modules, is_same)?,
            parts: Parts::new(&linkify, types)?,
            configs: Configs::new(py, templates),
            new: new.unbind(),
            class: class.unbind(),
        })
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.guard.traverse(&visit)?;
        self.parts.traverse(&visit)?;
        visit.call(&self.class)?;
        visit.call(&self.new)
    }

    /// `pretest`. Like all methods here, it gives nothing if the original code has to do it.
    #[pyo3(name = "pretest")]
    fn py_pretest(&self, me: &Bound<'_, PyAny>, text: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
        finish(self.pretest_found(me, text))
    }

    #[pyo3(name = "test")]
    fn py_test(&self, me: &Bound<'_, PyAny>, text: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
        finish(self.test_found(me, text))
    }

    /// `match`. An empty list stands for `None`.
    #[pyo3(name = "match")]
    fn py_match<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        text: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyList>>> {
        finish(self.match_found(me, text))
    }

    /// `match_at_start`. `False` stands for `None`.
    #[pyo3(name = "match_at_start")]
    fn py_match_at_start<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        text: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(self.start_found(me, text))
    }
}
