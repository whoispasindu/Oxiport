//! Remove ignored tokens while retaining the original spelling of literals.

use crate::lexer::scan;
use crate::stop::{Found, Stop::NotMine, Watch};
use crate::token::Limits;

pub fn compact(body: &str) -> Found<String> {
    let mut output = String::new();
    let mut previous = false;
    let mut watch = Watch::default();
    for token in scan(body, Limits::default())? {
        watch.step()?;
        if matches!(token.kind, "<SOF>" | "<EOF>" | "Comment") {
            continue;
        }
        let word = token.value.is_some();
        if previous && (word || token.kind == "...") {
            output.push(' ');
        }
        if token.kind == "BlockString" {
            output.push_str(&block_string(
                token.value.as_deref().ok_or(NotMine)?,
                true,
                &mut watch,
            )?);
        } else {
            output.push_str(body.get(token.bytes).ok_or(NotMine)?);
        }
        previous = word;
    }
    Ok(output)
}

pub fn block_string(value: &str, minimize: bool, watch: &mut Watch) -> Found<String> {
    let escaped = value.replace("\"\"\"", "\\\"\"\"");
    let single = !value.contains(['\n', '\r']);
    let mut leading = !single;
    for line in escaped.split(['\n', '\r']).skip(1) {
        watch.step()?;
        if !line.is_empty() && !line.starts_with([' ', '\t']) {
            leading = false;
            break;
        }
    }
    let triple = escaped.ends_with("\\\"\"\"");
    let trailing = value.ends_with('\\') || (value.ends_with('"') && !triple);
    let multi = !minimize && (!single || value.chars().count() > 70 || trailing || triple);
    let skip = single && value.starts_with([' ', '\t']);
    let before = if (multi && !skip) || leading {
        "\n"
    } else {
        ""
    };
    let after = if multi || trailing { "\n" } else { "" };
    Ok(format!("\"\"\"{before}{escaped}{after}\"\"\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacing_and_escapes() -> Found<()> {
        assert_eq!(compact(" { a, # hi\n ... B } ")?, "{a ...B}");
        assert_eq!(compact("\"\"\"\r  hi\r\"\"\" x")?, "\"\"\"hi\"\"\" x");
        assert!(compact("\"\\ud800\"").is_err());
        assert_eq!(compact("\"\\uD83D\\uDE00\"")?, "\"\\uD83D\\uDE00\"");
        Ok(())
    }
}
