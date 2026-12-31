//! Document compatibility mode rules from `InitialPhase.processDoctype`.

use crate::names::ascii_lower;

/// The document compatibility mode (`parser.compatMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompatMode {
    NoQuirks,
    Quirks,
    LimitedQuirks,
}

impl CompatMode {
    /// Returns the Python string value for `parser.compatMode`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoQuirks => "no quirks",
            Self::Quirks => "quirks",
            Self::LimitedQuirks => "limited quirks",
        }
    }
}

/// Public identifier prefixes that force quirks mode unconditionally.
const QUIRKY_PREFIXES: &[&str] = &[
    "+//silmaril//dtd html pro v0r11 19970101//",
    "-//advasoft ltd//dtd html 3.0 aswedit + extensions//",
    "-//as//dtd html 3.0 aswedit + extensions//",
    "-//ietf//dtd html 2.0 level 1//",
    "-//ietf//dtd html 2.0 level 2//",
    "-//ietf//dtd html 2.0 strict level 1//",
    "-//ietf//dtd html 2.0 strict level 2//",
    "-//ietf//dtd html 2.0 strict//",
    "-//ietf//dtd html 2.0//",
    "-//ietf//dtd html 2.1e//",
    "-//ietf//dtd html 3.0//",
    "-//ietf//dtd html 3.2 final//",
    "-//ietf//dtd html 3.2//",
    "-//ietf//dtd html 3//",
    "-//ietf//dtd html level 0//",
    "-//ietf//dtd html level 1//",
    "-//ietf//dtd html level 2//",
    "-//ietf//dtd html level 3//",
    "-//ietf//dtd html strict level 0//",
    "-//ietf//dtd html strict level 1//",
    "-//ietf//dtd html strict level 2//",
    "-//ietf//dtd html strict level 3//",
    "-//ietf//dtd html strict//",
    "-//ietf//dtd html//",
    "-//metrius//dtd metrius presentational//",
    "-//microsoft//dtd internet explorer 2.0 html strict//",
    "-//microsoft//dtd internet explorer 2.0 html//",
    "-//microsoft//dtd internet explorer 2.0 tables//",
    "-//microsoft//dtd internet explorer 3.0 html strict//",
    "-//microsoft//dtd internet explorer 3.0 html//",
    "-//microsoft//dtd internet explorer 3.0 tables//",
    "-//netscape comm. corp.//dtd html//",
    "-//netscape comm. corp.//dtd strict html//",
    "-//o'reilly and associates//dtd html 2.0//",
    "-//o'reilly and associates//dtd html extended 1.0//",
    "-//o'reilly and associates//dtd html extended relaxed 1.0//",
    "-//softquad software//dtd hotmetal pro 6.0::19990601::extensions to html 4.0//",
    "-//softquad//dtd hotmetal pro 4.0::19971010::extensions to html 4.0//",
    "-//spyglass//dtd html 2.0 extended//",
    "-//sq//dtd html 2.0 hotmetal + extensions//",
    "-//sun microsystems corp.//dtd hotjava html//",
    "-//sun microsystems corp.//dtd hotjava strict html//",
    "-//w3c//dtd html 3 1995-03-24//",
    "-//w3c//dtd html 3.2 draft//",
    "-//w3c//dtd html 3.2 final//",
    "-//w3c//dtd html 3.2//",
    "-//w3c//dtd html 3.2s draft//",
    "-//w3c//dtd html 4.0 frameset//",
    "-//w3c//dtd html 4.0 transitional//",
    "-//w3c//dtd html experimental 19960712//",
    "-//w3c//dtd html experimental 970421//",
    "-//w3c//dtd w3 html//",
    "-//w3o//dtd w3 html 3.0//",
    "-//webtechs//dtd mozilla html 2.0//",
    "-//webtechs//dtd mozilla html//",
];

fn is_html401_prefix(public_id: &str) -> bool {
    public_id.starts_with("-//w3c//dtd html 4.01 frameset//")
        || public_id.starts_with("-//w3c//dtd html 4.01 transitional//")
}

/// Computes the compatibility mode for a DOCTYPE token.
pub fn doctype_compat_mode(
    name: &str,
    public_id: Option<&str>,
    system_id: Option<&str>,
    correct: bool,
) -> CompatMode {
    let pub_lower = match public_id {
        Some(text) if !text.is_empty() => ascii_lower(text),
        _ => std::borrow::Cow::Borrowed(""),
    };
    let pub_str = pub_lower.as_ref();
    let ibm_system = system_id.is_some_and(|s| {
        !s.is_empty()
            && s.to_lowercase() == "http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd"
    });
    let quirky_exact = matches!(
        pub_str,
        "-//w3o//dtd w3 html strict 3.0//en//" | "-/w3c/dtd html 4.0 transitional/en" | "html"
    );
    if !correct
        || name != "html"
        || QUIRKY_PREFIXES.iter().any(|p| pub_str.starts_with(p))
        || quirky_exact
        || (is_html401_prefix(pub_str) && system_id.is_none())
        || ibm_system
    {
        return CompatMode::Quirks;
    }
    let xhtml_limited = pub_str.starts_with("-//w3c//dtd xhtml 1.0 frameset//")
        || pub_str.starts_with("-//w3c//dtd xhtml 1.0 transitional//");
    if xhtml_limited || (is_html401_prefix(pub_str) && system_id.is_some()) {
        return CompatMode::LimitedQuirks;
    }
    CompatMode::NoQuirks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doctype_modes() {
        assert_eq!(
            doctype_compat_mode("html", None, None, true),
            CompatMode::NoQuirks
        );
        assert_eq!(
            doctype_compat_mode(
                "html",
                Some("-//W3C//DTD HTML 4.01 Transitional//EN"),
                None,
                true
            ),
            CompatMode::Quirks
        );
        assert_eq!(
            doctype_compat_mode(
                "html",
                Some("-//W3C//DTD HTML 4.01 Transitional//EN"),
                Some("http://www.w3.org/TR/html4/loose.dtd"),
                true
            ),
            CompatMode::LimitedQuirks
        );
        assert_eq!(
            doctype_compat_mode("svg", None, None, true),
            CompatMode::Quirks
        );
    }
}
