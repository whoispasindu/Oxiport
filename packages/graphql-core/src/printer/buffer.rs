//! Count characters before rendering indentation and optional newlines.

use crate::stop::{Found, Watch};

#[derive(Debug)]
struct Part {
    text: String,
    block: bool,
    before: bool,
    after: bool,
}

#[derive(Default, Debug)]
pub(super) struct Buffer {
    parts: Vec<Part>,
    pub length: usize,
    newlines: usize,
}

pub(super) fn text(s: &str) -> Buffer {
    Buffer::new(s.to_owned(), false)
}

impl Buffer {
    pub fn new(value: String, block: bool) -> Self {
        if value.is_empty() {
            return Self::default();
        }
        Self {
            length: value.chars().count(),
            newlines: value.matches('\n').count(),
            parts: vec![Part {
                text: value,
                block,
                before: false,
                after: false,
            }],
        }
    }

    fn append(&mut self, other: Self) {
        if self.length == 0 {
            *self = other;
        } else {
            self.length = self.length.saturating_add(other.length);
            self.newlines = self.newlines.saturating_add(other.newlines);
            self.parts.extend(other.parts);
        }
    }

    fn indent(mut self) -> Self {
        if let Some(first) = self.parts.first_mut() {
            first.before = true;
            self.length = self
                .length
                .saturating_add(self.newlines.saturating_add(1).saturating_mul(2));
        }
        if let Some(last) = self.parts.last_mut() {
            last.after = true;
        }
        self
    }

    pub fn wrap(self, left: &str, right: &str) -> Self {
        if self.length == 0 {
            return self;
        }
        cat([text(left), self, text(right)])
    }

    pub fn render(self, max: usize, watch: &mut Watch) -> Found<String> {
        let mut output = String::new();
        let mut indent = String::new();
        let mut depth: usize = 0;
        for part in self.parts {
            watch.step()?;
            if part.before {
                if depth < max {
                    indent.push_str("  ");
                    output.push_str("  ");
                }
                depth = depth.saturating_add(1);
            }
            for (i, line) in part.text.split('\n').enumerate() {
                if i != 0 {
                    watch.step()?;
                    if !part.block && depth >= max {
                        output.push(' ');
                    } else {
                        output.push('\n');
                        output.push_str(&indent);
                    }
                }
                output.push_str(line);
            }
            if part.after {
                depth = depth.saturating_sub(1);
                indent.truncate(depth.saturating_mul(2));
            }
        }
        Ok(output)
    }
}

pub(super) fn join(items: impl IntoIterator<Item = Buffer>, sep: &str) -> Buffer {
    let mut result = Buffer::default();
    for item in items {
        if item.length == 0 {
            continue;
        }
        if result.length > 0 && !sep.is_empty() {
            result.append(text(sep));
        }
        result.append(item);
    }
    result
}

pub(super) fn cat<const N: usize>(items: [Buffer; N]) -> Buffer {
    join(items, "")
}

pub(super) fn block(items: Vec<Buffer>) -> Buffer {
    join(items, "\n").indent().wrap("{\n", "\n}")
}

fn long(items: &[Buffer], mut length: usize) -> bool {
    let mut sep = 0;
    for item in items {
        if item.length > 0 {
            length = length.saturating_add(sep).saturating_add(item.length);
            sep = 2;
        }
    }
    length > 80
}

pub(super) fn collection(items: Vec<Buffer>, list: bool) -> Buffer {
    if list {
        if long(&items, 2) {
            join(items, "\n").indent().wrap("[\n", "\n]")
        } else {
            cat([text("["), join(items, ", "), text("]")])
        }
    } else if long(&items, 4) {
        block(items)
    } else {
        cat([text("{ "), join(items, ", "), text(" }")])
    }
}

pub(super) fn args(items: Vec<Buffer>, prefix: Option<usize>, indent: bool) -> Buffer {
    let multiline = match prefix {
        Some(length) => long(&items, length.saturating_add(2)),
        None => items.iter().any(|item| item.newlines != 0),
    };
    if multiline {
        let lines = join(items, "\n");
        (if indent { lines.indent() } else { lines }).wrap("(\n", "\n)")
    } else {
        join(items, ", ").wrap("(", ")")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_width() -> Found<()> {
        let mut watch = Watch::default();
        let value = "é".repeat(78);
        let short = collection(vec![text(&value)], true);
        assert_eq!(short.render(1, &mut watch)?, format!("[{value}]"));
        let long = collection(vec![text(&value), text("x")], true);
        assert_eq!(long.render(0, &mut watch)?, format!("[ {value} x ]"));
        Ok(())
    }
}
