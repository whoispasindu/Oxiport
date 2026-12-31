//! Recursive descent over the non-comment tokens.

mod definitions;
mod selections;
mod values;

use crate::stop::{Found, Stop::NotMine, Watch};
use crate::token::Token;
use crate::tree::{Field, Kind, Node};
use Field::{Absent, Many, One};

#[derive(Debug)]
pub struct Options {
    pub fragments: bool,
    pub empty: bool,
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    last: usize,
    depth: usize,
    options: Options,
    nodes: Vec<Node>,
    watch: Watch,
}

pub fn run(kind: &str, tokens: &[Token], options: Options) -> Found<Vec<Node>> {
    let mut p = Parser {
        tokens,
        pos: 0,
        last: 0,
        depth: 0,
        options,
        nodes: Vec::new(),
        watch: Watch::default(),
    };
    p.require("<SOF>")?;
    match kind {
        "document" => {
            let mut defs = Vec::new();
            while !p.at("<EOF>") {
                defs.push(p.definition()?.index()?);
            }
            if defs.is_empty() {
                return Err(NotMine);
            }
            p.require("<EOF>")?;
            p.node(Kind::Document, 0, vec![Many(defs)]);
            return Ok(p.nodes);
        }
        "value" | "const_value" => p.value(kind == "const_value")?,
        "type" => p.type_ref()?,
        _ => return Err(NotMine),
    };
    p.require("<EOF>")?;
    Ok(p.nodes)
}

impl Field {
    fn index(self) -> Found<usize> {
        match self {
            One(i) => Ok(i),
            _ => Err(NotMine),
        }
    }

    fn absent(&self) -> bool {
        matches!(self, Absent)
    }
}

impl Parser<'_> {
    fn node(&mut self, kind: Kind, start: usize, fields: Vec<Field>) -> Field {
        let index = self.nodes.len();
        self.nodes.push(Node {
            kind,
            start,
            end: self.last,
            fields,
        });
        One(index)
    }

    fn nested(&mut self, parse: impl FnOnce(&mut Self) -> Found<Field>) -> Found<Field> {
        if self.depth >= 100 {
            return Err(NotMine);
        }
        self.depth += 1;
        let result = parse(self);
        self.depth -= 1;
        result
    }

    fn kind(&self) -> &'static str {
        self.tokens.get(self.pos).map_or("", |t| t.kind)
    }

    fn at(&self, kind: &str) -> bool {
        self.kind() == kind
    }

    fn word(&self) -> Found<&str> {
        self.tokens
            .get(self.pos)
            .filter(|t| t.kind == "Name")
            .and_then(|t| t.value.as_deref())
            .ok_or(NotMine)
    }

    fn advance(&mut self) -> Found<()> {
        self.last = self.pos;
        loop {
            self.watch.step()?;
            self.pos = self.pos.checked_add(1).ok_or(NotMine)?;
            if !self.at("Comment") {
                return Ok(());
            }
        }
    }

    fn eat(&mut self, kind: &str) -> Found<bool> {
        if !self.at(kind) {
            return Ok(false);
        }
        self.advance()?;
        Ok(true)
    }

    fn require(&mut self, kind: &str) -> Found<()> {
        self.eat(kind)?.then_some(()).ok_or(NotMine)
    }

    fn keyword(&mut self, word: &str) -> Found<bool> {
        if self.word().ok() != Some(word) {
            return Ok(false);
        }
        self.advance()?;
        Ok(true)
    }

    fn name(&mut self) -> Found<Field> {
        let start = self.pos;
        self.require("Name")?;
        Ok(self.node(Kind::Name, start, vec![Field::Text(start)]))
    }

    fn operation(&mut self) -> Found<Field> {
        let op = match self.word()? {
            "query" => "query",
            "subscription" => "subscription",
            "mutation" => "mutation",
            _ => return Err(NotMine),
        };
        self.advance()?;
        Ok(Field::Operation(op))
    }

    fn description(&mut self) -> Found<Field> {
        if matches!(self.kind(), "String" | "BlockString") {
            self.value(true)
        } else {
            Ok(Absent)
        }
    }

    fn group(
        &mut self,
        open: &str,
        close: &str,
        empty: bool,
        mut item: impl FnMut(&mut Self) -> Found<Field>,
    ) -> Found<Field> {
        self.require(open)?;
        let mut items = Vec::new();
        while !self.eat(close)? {
            items.push(item(self)?.index()?);
        }
        if !empty && items.is_empty() {
            return Err(NotMine);
        }
        Ok(Many(items))
    }

    fn optional(
        &mut self,
        open: &str,
        close: &str,
        item: impl FnMut(&mut Self) -> Found<Field>,
    ) -> Found<Field> {
        if !self.at(open) {
            return Ok(Absent);
        }
        self.group(open, close, false, item)
    }

    fn separated(&mut self, sep: &str, item: fn(&mut Self) -> Found<Field>) -> Found<Field> {
        self.eat(sep)?;
        let mut items = vec![item(self)?.index()?];
        while self.eat(sep)? {
            items.push(item(self)?.index()?);
        }
        Ok(Many(items))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::scan;

    fn parse(text: &str) -> Found<Vec<Node>> {
        run(
            "document",
            &scan(text, Default::default())?,
            Options {
                fragments: true,
                empty: true,
            },
        )
    }

    #[test]
    fn documents() {
        for text in [
            "{}",
            "query Q($a: [Int!] = [1]) { ...F(a: $a) } fragment F on T {}",
            "type A implements & I & J { f(arg: Int): T } extend type A @x",
            "directive @foo @bar repeatable on | FIELD | QUERY",
        ] {
            assert!(parse(text).is_ok(), "{text}");
        }
        for text in [
            "",
            "type A {}",
            "{ a(x:) }",
            "extend scalar X",
            "enum E { false }",
            "directive @bad on UNKNOWN",
            "fragment on on T {}",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn fixture_fields() -> Found<()> {
        for source in [
            include_str!("../../tests/upstream/fixtures/kitchen_sink.graphql"),
            include_str!("../../tests/upstream/fixtures/schema_kitchen_sink.graphql"),
        ] {
            let nodes = parse(source)?;
            for node in nodes {
                assert_eq!(
                    node.fields.len(),
                    node.kind.fields().len(),
                    "{:?}",
                    node.kind
                );
                assert!(node.start <= node.end);
            }
        }
        Ok(())
    }

    #[test]
    fn nesting_limit() {
        for n in [100, 101] {
            let source = format!("{}x{}", "{x".repeat(n), "}".repeat(n));
            assert_eq!(parse(&source).is_ok(), n == 100);
        }
    }
}
