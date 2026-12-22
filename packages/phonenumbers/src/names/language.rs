//! Choosing the best language.

use pyo3::prelude::*;

use crate::number::{optional_string, string};
use crate::stop::Step;

/// The language that a program asks for.
#[derive(Clone, Debug)]
pub struct Language {
    pub code: String,
    pub script: Option<String>,
    pub region: Option<String>,
}

impl Language {
    /// Read the arguments `lang`, `script` and `region`.
    pub fn read(
        code: &Bound<'_, PyAny>,
        script: Option<&Bound<'_, PyAny>>,
        region: Option<&Bound<'_, PyAny>>,
    ) -> Step<Self> {
        Ok(Self {
            code: string(code)?,
            script: optional_string(script)?,
            region: optional_string(region)?,
        })
    }

    /// The best text for this language, like `_find_lang`.
    pub fn choose<T>(&self, find: impl Fn(&str) -> Step<Option<T>>) -> Step<Option<T>> {
        let code = &self.code;
        let script = self
            .script
            .as_ref()
            .map(|script| format!("{code}_{script}"));
        let region = self
            .region
            .as_ref()
            .map(|region| format!("{code}_{region}"));
        let full = match (&script, &self.region) {
            (Some(script), Some(region)) => Some(format!("{script}_{region}")),
            _ => None,
        };
        let longest = full.as_ref().or(script.as_ref()).or(region.as_ref());
        if matches!(
            longest.unwrap_or(code).as_str(),
            "zh_TW" | "zh_HK" | "zh_MO"
        ) && let Some(found) = find("zh_Hant")?
        {
            return Ok(Some(found));
        }
        for name in [full.as_ref(), script.as_ref(), region.as_ref(), Some(code)]
            .into_iter()
            .flatten()
        {
            if let Some(found) = find(name)? {
                return Ok(Some(found));
            }
        }
        if matches!(code.as_str(), "zh" | "ja" | "ko") {
            return Ok(None);
        }
        find("en")
    }
}
