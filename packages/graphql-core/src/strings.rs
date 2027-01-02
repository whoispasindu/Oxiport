//! Decode quoted and block string tokens.

use crate::lexer::Lexer;
use crate::stop::{Found, Stop::NotMine, Watch};

impl Lexer<'_> {
    pub fn quoted(&mut self) -> Found<String> {
        self.take()?;
        let mut value = String::new();
        loop {
            match self.take()? {
                '"' => return Ok(value),
                '\n' | '\r' => return Err(NotMine),
                '\\' => value.push(self.escape()?),
                c => value.push(c),
            }
        }
    }

    fn escape(&mut self) -> Found<char> {
        Ok(match self.take()? {
            c @ ('"' | '\\' | '/') => c,
            'b' => '\x08',
            'f' => '\x0c',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'u' if self.peek() == Some('{') => {
                self.take()?;
                let mut code = self.hex()?;
                while self.peek() != Some('}') {
                    code = code.checked_mul(16).ok_or(NotMine)? | self.hex()?;
                }
                self.take()?;
                char::from_u32(code).ok_or(NotMine)?
            }
            'u' => self.fixed()?,
            _ => return Err(NotMine),
        })
    }

    fn hex(&mut self) -> Found<u32> {
        self.take()?.to_digit(16).ok_or(NotMine)
    }

    fn unit(&mut self) -> Found<u16> {
        let mut code = 0;
        for _ in 0..4 {
            code = (code << 4) | self.hex()?;
        }
        u16::try_from(code).map_err(|_| NotMine)
    }

    fn fixed(&mut self) -> Found<char> {
        let first = self.unit()?;
        if let Some(c) = char::from_u32(first.into()) {
            return Ok(c);
        }
        if self.take()? != '\\' || self.take()? != 'u' {
            return Err(NotMine);
        }
        char::decode_utf16([first, self.unit()?])
            .next()
            .ok_or(NotMine)?
            .map_err(|_| NotMine)
    }

    fn triple(&mut self) -> Found<()> {
        for _ in 0..3 {
            self.take()?;
        }
        Ok(())
    }

    pub fn block(&mut self) -> Found<String> {
        self.triple()?;
        let mut lines = Vec::new();
        let mut line = String::new();
        loop {
            if self.rest.starts_with("\"\"\"") {
                self.triple()?;
                lines.push(line);
                return dedent(&lines, &mut self.watch);
            }
            if self.rest.starts_with("\\\"\"\"") {
                self.take()?;
                self.triple()?;
                line.push_str("\"\"\"");
            } else if matches!(self.peek(), Some('\n' | '\r')) {
                self.newline()?;
                lines.push(std::mem::take(&mut line));
            } else {
                line.push(self.take()?);
            }
        }
    }
}

fn dedent(lines: &[String], watch: &mut Watch) -> Found<String> {
    let mut first = None;
    let mut last = 0;
    let mut common = usize::MAX;
    for (i, line) in lines.iter().enumerate() {
        watch.step()?;
        let trimmed = line.trim_start_matches([' ', '\t']);
        if !trimmed.is_empty() {
            first.get_or_insert(i);
            last = i;
            if i != 0 {
                common = common.min(line.len().saturating_sub(trimmed.len()));
            }
        }
    }
    let Some(first) = first else {
        return Ok(String::new());
    };
    let mut result = String::new();
    for (i, line) in lines
        .iter()
        .enumerate()
        .take(last.saturating_add(1))
        .skip(first)
    {
        watch.step()?;
        if i != first {
            result.push('\n');
        }
        result.push_str(if i == 0 {
            line
        } else {
            line.get(common..).unwrap_or_default()
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indentation() -> Found<()> {
        let lines = ["", "  one", " ", "\t  two", ""].map(String::from);
        assert_eq!(dedent(&lines, &mut Watch::default())?, "one\n\n two");
        Ok(())
    }
}
