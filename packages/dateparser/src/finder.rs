//! Lazily yields applicable locales matching `DateDataParser._get_applicable_locales`.

use std::sync::Mutex;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyIterator, PyString};

use crate::assemble::{LanguageState, language_of};
use crate::chars::{Text, with_chars};
use crate::options::Options;
use crate::stop::{Step, Stop};
use crate::zones;

static DEFAULT_LOCALES: Mutex<Vec<CachedLocale>> = Mutex::new(Vec::new());

struct CachedLocale {
    shortname: Py<PyString>,
    locale: Py<PyAny>,
    state: Py<LanguageState>,
    native_state: Py<LanguageState>,
    has_variant: bool,
}

impl CachedLocale {
    fn clone_ref(&self, py: Python<'_>) -> Self {
        Self {
            shortname: self.shortname.clone_ref(py),
            locale: self.locale.clone_ref(py),
            state: self.state.clone_ref(py),
            native_state: self.native_state.clone_ref(py),
            has_variant: self.has_variant,
        }
    }
}

/// An applicable locale paired with its compiled Rust state.
pub struct Candidate {
    /// Original Python `Locale` instance.
    pub locale: Py<PyAny>,
    /// Compiled state for this locale.
    pub state: Py<LanguageState>,
    /// The text as `Language::split` cuts it, if the search already had to do so.
    pub words: Option<Vec<Text>>,
}

/// Yields applicable locales one by one, loading languages only when reached.
pub struct Finder<'py> {
    py: Python<'py>,
    text: Text,
    letter_free: bool,
    has_variant_letters: bool,
    stripped: Option<Option<Text>>,
    loader: Py<PyAny>,
    loaded_locales: Option<Py<PyDict>>,
    languages: Py<PyAny>,
    locales: Py<PyAny>,
    region: Py<PyAny>,
    use_given_order: bool,
    use_cache: bool,
    index: usize,
    iter: Option<Bound<'py, PyIterator>>,
    exhausted: bool,
    variant_locales: Vec<CachedLocale>,
    variant_index: usize,
    yielded_locales: Vec<Py<PyAny>>,
    yielded_orders: Vec<Option<String>>,
}

impl<'py> Finder<'py> {
    /// Creates a new locale finder for `text` using the configuration of `parser`.
    pub fn new(parser: &Bound<'py, PyAny>, _options: &Options, text: Text) -> Step<Self> {
        let py = parser.py();
        let letter_free = with_chars(py, &[&text], |chars| {
            Ok(!text.iter().any(|&c| chars.is_alpha(c)))
        })?;
        let has_variant_letters = text
            .iter()
            .any(|&c| matches!(c, '\u{06cc}' | '\u{06a9}' | '\u{064a}' | '\u{0643}'));
        let loader = parser.call_method0(intern!(py, "_get_locale_loader"))?;
        let languages = parser.getattr(intern!(py, "languages"))?;
        let locales = parser.getattr(intern!(py, "locales"))?;
        let region = parser.getattr(intern!(py, "region"))?;
        let use_given_order = parser
            .getattr(intern!(py, "use_given_order"))?
            .is_truthy()?
            || parser
                .getattr(intern!(py, "_settings"))?
                .getattr(intern!(py, "USE_GIVEN_LANGUAGE_ORDER"))?
                .is_truthy()?;
        let (use_cache, loaded_locales) =
            init_cache(py, &loader, &languages, &locales, &region, use_given_order)?;
        Ok(Self {
            py,
            text,
            letter_free,
            has_variant_letters,
            stripped: None,
            loader: loader.unbind(),
            loaded_locales,
            languages: languages.unbind(),
            locales: locales.unbind(),
            region: region.unbind(),
            use_given_order,
            use_cache,
            index: 0,
            iter: None,
            exhausted: false,
            variant_locales: Vec::new(),
            variant_index: 0,
            yielded_locales: Vec::new(),
            yielded_orders: Vec::new(),
        })
    }

    /// Returns the next applicable locale candidate, or `None` when none remain.
    pub fn next_candidate(&mut self) -> Step<Option<Candidate>> {
        loop {
            let Some((entry, use_native)) = self.next_raw()? else {
                return Ok(None);
            };
            let order = entry.state.bind(self.py).get().language.date_order.clone();
            if self.already_yielded(&entry.locale, order.as_deref()) {
                continue;
            }
            let applicable_state = if use_native {
                &entry.native_state
            } else {
                &entry.state
            };
            let Some(words) = self.known_words(applicable_state)? else {
                continue;
            };
            self.record_yielded(&entry.locale, order);
            return Ok(Some(Candidate {
                locale: entry.locale,
                words: words.filter(|_| !entry.has_variant),
                state: entry.state,
            }));
        }
    }

    fn next_raw(&mut self) -> Step<Option<(CachedLocale, bool)>> {
        if !self.exhausted
            && let Some(entry) = self.next_primary()?
        {
            if entry.has_variant {
                self.variant_locales.push(entry.clone_ref(self.py));
            }
            return Ok(Some((entry, true)));
        }
        Ok(self.next_variant().map(|entry| (entry, false)))
    }

    fn next_primary(&mut self) -> Step<Option<CachedLocale>> {
        if self.use_cache
            && self.iter.is_none()
            && let Some(entry) = self.next_cached(self.index)?
        {
            if self.is_loaded_match(&entry)? {
                self.index = self.index.saturating_add(1);
                return Ok(Some(entry));
            }
            self.use_cache = false;
        }
        if self.iter.is_none() {
            self.open_generator()?;
        }
        if self.exhausted {
            return Ok(None);
        }
        let next_item = {
            let Some(iter) = self.iter.as_mut() else {
                return Ok(None);
            };
            iter.next()
        };
        match next_item {
            Some(Ok(locale_obj)) => {
                let entry = self.build_entry(locale_obj)?;
                if self.use_cache && self.is_loaded_match(&entry)? {
                    self.record_default(self.index, &entry)?;
                }
                self.index = self.index.saturating_add(1);
                Ok(Some(entry))
            }
            Some(Err(err)) => Err(Stop::Raise(err)),
            None => {
                self.exhausted = true;
                Ok(None)
            }
        }
    }

    fn next_variant(&mut self) -> Option<CachedLocale> {
        if !self.has_variant_letters {
            return None;
        }
        let entry = self
            .variant_locales
            .get(self.variant_index)?
            .clone_ref(self.py);
        self.variant_index = self.variant_index.saturating_add(1);
        Some(entry)
    }

    fn open_generator(&mut self) -> Step<()> {
        let py = self.py;
        let kwargs = PyDict::new(py);
        kwargs.set_item(intern!(py, "languages"), self.languages.bind(py))?;
        kwargs.set_item(intern!(py, "locales"), self.locales.bind(py))?;
        kwargs.set_item(intern!(py, "region"), self.region.bind(py))?;
        kwargs.set_item(intern!(py, "use_given_order"), self.use_given_order)?;
        let locales =
            self.loader
                .bind(py)
                .call_method(intern!(py, "get_locales"), (), Some(&kwargs))?;
        let mut iter = locales.try_iter()?;
        for _ in 0..self.index {
            match iter.next() {
                Some(Ok(_)) => {}
                Some(Err(err)) => return Err(Stop::Raise(err)),
                None => {
                    self.exhausted = true;
                    break;
                }
            }
        }
        self.iter = Some(iter);
        Ok(())
    }

    fn build_entry(&self, locale: Bound<'py, PyAny>) -> Step<CachedLocale> {
        let py = self.py;
        let shortname = locale
            .getattr(intern!(py, "shortname"))?
            .cast_into::<PyString>()
            .map_err(|_| Stop::Decline)?
            .unbind();
        let state = language_of(&locale)?;
        let native = locale.getattr(intern!(py, "_native"))?;
        let has_variant = !native.is(&locale);
        let native_state = if has_variant {
            language_of(&native)?
        } else {
            state.clone_ref(py)
        };
        Ok(CachedLocale {
            shortname,
            locale: locale.unbind(),
            state,
            native_state,
            has_variant,
        })
    }

    fn next_cached(&self, index: usize) -> Step<Option<CachedLocale>> {
        let guard = DEFAULT_LOCALES.lock().map_err(|_| Stop::Decline)?;
        Ok(guard.get(index).map(|entry| entry.clone_ref(self.py)))
    }

    fn record_default(&self, index: usize, entry: &CachedLocale) -> Step<()> {
        let mut guard = DEFAULT_LOCALES.lock().map_err(|_| Stop::Decline)?;
        if guard.len() == index {
            guard.push(entry.clone_ref(self.py));
        }
        Ok(())
    }

    fn is_loaded_match(&self, entry: &CachedLocale) -> Step<bool> {
        let Some(loaded) = &self.loaded_locales else {
            return Ok(false);
        };
        match loaded
            .bind(self.py)
            .get_item(entry.shortname.bind(self.py))?
        {
            Some(obj) => Ok(obj.is(entry.locale.bind(self.py))),
            None => Ok(false),
        }
    }

    fn already_yielded(&self, locale: &Py<PyAny>, order: Option<&str>) -> bool {
        let py = self.py;
        let bound = locale.bind(py);
        if self
            .yielded_locales
            .iter()
            .any(|seen| seen.bind(py).is(bound))
        {
            return true;
        }
        self.letter_free
            && self
                .yielded_orders
                .iter()
                .any(|seen| seen.as_deref() == order)
    }

    fn record_yielded(&mut self, locale: &Py<PyAny>, order: Option<String>) {
        self.yielded_locales.push(locale.clone_ref(self.py));
        if self.letter_free {
            self.yielded_orders.push(order);
        }
    }

    /// Whether the language of `state` knows the text, and if so its words. The words are missing
    /// if it only knows the text without its time zone.
    fn known_words(&mut self, state: &Py<LanguageState>) -> Step<Option<Option<Vec<Text>>>> {
        let py = self.py;
        let lang = &state.get().language;
        let text = &self.text;
        let words = with_chars(py, &[text], |chars| {
            let words = lang.split(chars, text, false)?;
            Ok(lang.knows(chars, &words)?.then_some(words))
        })?;
        if words.is_some() {
            return Ok(Some(words));
        }
        self.ensure_stripped()?;
        let Some(stripped) = self.stripped.as_ref().and_then(Option::as_deref) else {
            return Ok(None);
        };
        let known = with_chars(py, &[stripped], |chars| lang.is_applicable(chars, stripped))?;
        Ok(known.then_some(None))
    }

    fn ensure_stripped(&mut self) -> Step<()> {
        if self.stripped.is_some() {
            return Ok(());
        }
        let table = zones::zones(self.py)?;
        let text = &self.text;
        let popped = with_chars(self.py, &[text], |chars| {
            let (stripped, _) = table.pop(chars, text)?;
            Ok(if stripped == *text {
                None
            } else {
                Some(stripped)
            })
        })?;
        self.stripped = Some(popped);
        Ok(())
    }
}

fn init_cache(
    py: Python<'_>,
    loader: &Bound<'_, PyAny>,
    languages: &Bound<'_, PyAny>,
    locales: &Bound<'_, PyAny>,
    region: &Bound<'_, PyAny>,
    use_given_order: bool,
) -> Step<(bool, Option<Py<PyDict>>)> {
    let is_default = is_default_loader(py, loader)?
        && languages.is_none()
        && !locales.is_truthy()?
        && !region.is_truthy()?
        && !use_given_order;
    if !is_default {
        return Ok((false, None));
    }
    let dict = loader
        .getattr(intern!(py, "_loaded_locales"))?
        .cast_into::<PyDict>()
        .ok()
        .map(Bound::unbind);
    Ok((dict.is_some(), dict))
}

fn is_default_loader(py: Python<'_>, loader: &Bound<'_, PyAny>) -> Step<bool> {
    let loader_mod = py.import(intern!(py, "oxiport_dateparser.languages.loader"))?;
    let loader_cls = loader_mod.getattr(intern!(py, "LocaleDataLoader"))?;
    Ok(loader.get_type().is(&loader_cls))
}
