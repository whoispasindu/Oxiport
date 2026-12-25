//! Gives a path the form that patterns are compared with.

use std::borrow::Cow;

/// Turns the separators into slashes, and takes one slash or `./` from the start.
pub fn normal<'t, T>(text: &'t str, separators: &[(T, String)]) -> Cow<'t, str> {
    let mut text = Cow::Borrowed(text);
    for (_, separator) in separators {
        if text.contains(separator.as_str()) {
            text = Cow::Owned(text.replace(separator.as_str(), "/"));
        }
    }
    match text {
        Cow::Borrowed(text) => Cow::Borrowed(relative(text)),
        Cow::Owned(text) => Cow::Owned(relative(&text).to_owned()),
    }
}

fn relative(text: &str) -> &str {
    text.strip_prefix('/')
        .or_else(|| text.strip_prefix("./"))
        .unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_start_is_taken() {
        let windows = [((), "\\".to_owned())];
        assert_eq!(normal::<()>("//a", &[]), "/a");
        assert_eq!(normal("./.\\a", &windows), "./a");
        assert_eq!(normal(".\\a\\b", &windows), "a/b");
        assert_eq!(normal::<()>(".\\a", &[]), ".\\a");
    }
}
