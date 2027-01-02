//! Quoted GraphQL string literals.

use std::fmt::Write;

use crate::stop::{Found, Stop::NotMine, Watch};

pub(super) fn quoted(value: &str, watch: &mut Watch) -> Found<String> {
    let mut out = String::from("\"");
    for c in value.chars() {
        watch.step()?;
        match c {
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\0'..='\x1f' | '\x7f'..='\u{9f}' => {
                write!(out, "\\u{:04X}", c as u32).map_err(|_| NotMine)?
            }
            _ => out.push(c),
        }
    }
    out.push('"');
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes() -> Found<()> {
        assert_eq!(
            quoted("\x0b\n\u{9f}é", &mut Watch::default())?,
            "\"\\u000B\\n\\u009Fé\""
        );
        Ok(())
    }
}
