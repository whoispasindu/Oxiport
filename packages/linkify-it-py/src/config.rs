//! Reads the patterns of an object, and finds out what they were made from.

use std::sync::{Arc, Mutex};

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

use crate::scan::classes::is_known;
use crate::scan::{Rules, TWO_LETTERS, Tlds};
use crate::stop::{Found, Stop};

/// The keys of `self.re` that the calls use, in the order of `Role`.
const KEYS: [&str; 8] = [
    "pretest",
    "schema_test",
    "schema_search",
    "schema_at_start",
    "host_fuzzy_test",
    "link_fuzzy",
    "link_no_ip_fuzzy",
    "email_fuzzy",
];

/// How many sets of patterns are remembered.
const KEPT: usize = 64;

#[derive(Debug, Clone, Copy)]
pub enum Role {
    Pretest,
    SchemaTest,
    SchemaSearch,
    SchemaAtStart,
    HostTest,
    Link,
    LinkNoIp,
    Email,
}

/// The patterns as `build_re` makes them for one value of `---`.
#[derive(Debug, FromPyObject)]
#[pyo3(from_item_all)]
pub struct Templates {
    tpl_host_fuzzy_test: String,
    tpl_email_fuzzy: String,
    tpl_link_fuzzy: String,
    tpl_link_no_ip_fuzzy: String,
    #[pyo3(item("src_ZPCc"))]
    src_zpcc: String,
    src_xn: String,
    /// The patterns that the validators compile later.
    pub http: String,
    pub not_http: String,
    pub mailto: String,
}

/// The patterns at `KEYS`.
#[derive(Debug)]
struct Strings(Vec<Py<PyString>>);

/// Some patterns of an object, and their places in `KEYS`.
type Live<'py> = Vec<(usize, Bound<'py, PyString>)>;

impl Strings {
    fn are_objects(&self, live: &Live<'_>) -> bool {
        live.iter()
            .all(|(place, string)| self.0.get(*place).is_some_and(|own| own.is(string)))
    }

    fn are_equal(&self, live: &Live<'_>) -> PyResult<bool> {
        for (place, string) in live {
            let Some(own) = self.0.get(*place) else {
                return Ok(false);
            };
            if !own.is(string) && own.bind(string.py()).to_cow()? != string.to_cow()? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// A set of patterns that is understood.
#[derive(Debug)]
pub struct Config {
    strings: Strings,
    pub rules: Rules,
}

/// The templates, and what has been read with them.
#[derive(Debug)]
pub struct Configs {
    templates: [Templates; 2],
    keys: Vec<Py<PyString>>,
    known: Mutex<Vec<Arc<Config>>>,
    /// Patterns that only the original code understands.
    others: Mutex<Vec<Arc<Strings>>>,
}

/// Whether `text` is `template` with `%TLDS%` replaced by `tlds`.
fn is_filled(mut text: &str, template: &str, tlds: &str) -> bool {
    for (number, piece) in template.split("%TLDS%").enumerate() {
        if number > 0 {
            let Some(rest) = text.strip_prefix(tlds) else {
                return false;
            };
            text = rest;
        }
        let Some(rest) = text.strip_prefix(piece) else {
            return false;
        };
        text = rest;
    }
    text.is_empty()
}

/// The prefixes of an alternation that `_escape_re` wrote.
fn read_schemas(list: &str) -> Option<Vec<Vec<char>>> {
    const SPECIAL: &str = ".?*+^$[]\\(){}|-";
    let mut names = Vec::new();
    let mut name = Vec::new();
    let mut chars = list.chars();
    while let Some(c) = chars.next() {
        match c {
            '|' => names.push(std::mem::take(&mut name)),
            '\\' => name.push(chars.next().filter(|&next| SPECIAL.contains(next))?),
            _ if SPECIAL.contains(c) && c != '-' => return None,
            _ if c.is_ascii() => name.push(c),
            _ => return None,
        }
    }
    names.push(name);
    names.iter().all(|name| !name.is_empty()).then_some(names)
}

/// A TLD without a meaning of its own in a pattern.
fn is_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(is_known)
}

/// The alternatives of `src_tlds`.
fn read_tlds(mut list: &str, punycode: &str) -> Option<Tlds> {
    let mut tlds = Tlds::default();
    let two_letters = format!("(?a:{TWO_LETTERS})");
    for rank in 0.. {
        list = if let Some(rest) = list.strip_prefix(&two_letters) {
            tlds.add_two_letters(rank);
            rest
        } else if let Some(rest) = list.strip_prefix(punycode) {
            tlds.add_punycode(rank);
            rest
        } else if let Some(rest) = list.strip_prefix("(?a:") {
            let (name, rest) = rest.split_once(')')?;
            if !(name.is_ascii() && is_name(name)) {
                return None;
            }
            tlds.add_ascii(name, rank);
            rest
        } else {
            let end = list.find('|').unwrap_or(list.len());
            let (name, rest) = list.split_at_checked(end)?;
            if name.is_ascii() || !is_name(name) {
                return None;
            }
            tlds.add_other(name, rank);
            rest
        };
        if list.is_empty() {
            return Some(tlds);
        }
        list = list.strip_prefix('|')?;
    }
    None
}

impl Templates {
    /// Whether all patterns are the ones that are made from `tlds` and `schemas`.
    fn made(&self, strings: &[&str; 8], tlds: &str, schemas: &str) -> bool {
        let [pretest, test, search, start, host, link, no_ip, email] = *strings;
        let expected = format!("(^|(?!_)(?:[><\u{ff5c}]|{}))({schemas})", self.src_zpcc);
        test == expected
            && search == expected
            && start.strip_prefix('^') == Some(test)
            && pretest == format!("({test})|({host})|@")
            && is_filled(host, &self.tpl_host_fuzzy_test, tlds)
            && is_filled(link, &self.tpl_link_fuzzy, tlds)
            && is_filled(no_ip, &self.tpl_link_no_ip_fuzzy, tlds)
            && is_filled(email, &self.tpl_email_fuzzy, tlds)
    }

    /// Takes the TLDs and the prefixes out of the patterns.
    fn read(&self, strings: &[&str; 8], dash: bool) -> Option<Rules> {
        let [_, test, _, _, host, ..] = *strings;
        let (before, after) = self.tpl_host_fuzzy_test.split_once("%TLDS%")?;
        let tlds = host.strip_prefix(before)?.strip_suffix(after)?;
        let head = format!("(^|(?!_)(?:[><\u{ff5c}]|{}))(", self.src_zpcc);
        let schemas = test.strip_prefix(&head)?.strip_suffix(')')?;
        if !self.made(strings, tlds, schemas) {
            return None;
        }
        Some(Rules {
            dash,
            schemas: read_schemas(schemas)?,
            tlds: read_tlds(tlds, &self.src_xn)?,
        })
    }
}

/// The string at a key of `self.re`.
fn string<'py>(re: &Bound<'py, PyDict>, key: &Py<PyString>) -> Found<Bound<'py, PyString>> {
    let value = re.get_item(key)?.ok_or(Stop::NotMine)?;
    value
        .cast_into_exact::<PyString>()
        .map_err(|_| Stop::NotMine)
}

fn listed<T>(list: &Mutex<Vec<Arc<T>>>) -> Found<Vec<Arc<T>>> {
    Ok(list.lock().map_err(|_| Stop::NotMine)?.clone())
}

/// Adds something to a list, and drops what was added first if there is too much.
fn keep<T>(list: &Mutex<Vec<Arc<T>>>, new: Arc<T>) -> Found<()> {
    let mut list = list.lock().map_err(|_| Stop::NotMine)?;
    list.truncate(KEPT - 1);
    list.insert(0, new);
    Ok(())
}

impl Configs {
    pub fn new(py: Python<'_>, templates: [Templates; 2]) -> Self {
        Self {
            templates,
            keys: KEYS
                .iter()
                .map(|key| PyString::intern(py, key).unbind())
                .collect(),
            known: Mutex::default(),
            others: Mutex::default(),
        }
    }

    pub fn templates(&self, dash: bool) -> &Templates {
        let [plain, with_dash] = &self.templates;
        if dash { with_dash } else { plain }
    }

    /// What `self.re` stands for, as far as the patterns in `roles` go.
    pub fn find(&self, re: &Bound<'_, PyDict>, roles: &[Role]) -> Found<Arc<Config>> {
        let mut live = Vec::with_capacity(roles.len());
        for &role in roles {
            let key = self.keys.get(role as usize).ok_or(Stop::NotMine)?;
            live.push((role as usize, string(re, key)?));
        }
        let known = listed(&self.known)?;
        if let Some(config) = known.iter().find(|one| one.strings.are_objects(&live)) {
            return Ok(config.clone());
        }
        for config in known {
            if config.strings.are_equal(&live)? {
                return Ok(config);
            }
        }
        self.read(re)
    }

    fn read(&self, re: &Bound<'_, PyDict>) -> Found<Arc<Config>> {
        let all: Live<'_> = self
            .keys
            .iter()
            .enumerate()
            .map(|(place, key)| Ok((place, string(re, key)?)))
            .collect::<Found<_>>()?;
        for other in listed(&self.others)? {
            if other.are_equal(&all)? {
                return Err(Stop::NotMine);
            }
        }
        let texts: Vec<_> = all
            .iter()
            .map(|(_, one)| one.to_cow().map_err(|_| Stop::NotMine))
            .collect::<Found<_>>()?;
        let texts: Vec<&str> = texts.iter().map(|one| one.as_ref()).collect();
        let texts: [&str; 8] = texts.try_into().map_err(|_| Stop::NotMine)?;
        let rules = [false, true]
            .into_iter()
            .find_map(|dash| self.templates(dash).read(&texts, dash));
        let strings = Strings(all.iter().map(|(_, one)| one.clone().unbind()).collect());
        let Some(rules) = rules else {
            keep(&self.others, Arc::new(strings))?;
            return Err(Stop::NotMine);
        };
        let config = Arc::new(Config { strings, rules });
        keep(&self.known, config.clone())?;
        Ok(config)
    }
}
