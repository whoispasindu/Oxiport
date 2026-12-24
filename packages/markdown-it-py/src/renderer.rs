//! `RendererHTML` for the rules the library comes with.

use std::fmt::Write;

use crate::chars::{escape_html, is_trim_char, md_trim, unescape_all};
use crate::config::{BREAKS, Context, EDITABLE, Outcome, XHTML};
use crate::token::{Attr, Meta, Token};

fn attributes<'a>(attrs: impl IntoIterator<Item = (&'a str, &'a Attr)>, out: &mut String) {
    for (name, value) in attrs {
        out.push(' ');
        escape_html(name, out);
        out.push_str("=\"");
        match value {
            Attr::Text(text) => escape_html(text, out),
            Attr::Shared(text) => escape_html(text, out),
            Attr::Number(number) => {
                let _ = write!(out, "{number}");
            }
        }
        out.push('"');
    }
}

fn attrs_of(token: &Token) -> impl Iterator<Item = (&str, &Attr)> {
    token.attrs.iter().map(|(name, value)| (*name, value))
}

fn inline_text(tokens: &[Token], out: &mut String) {
    for token in tokens {
        match token.kind {
            "text" | "code_inline" | "html_inline" | "html_block" => out.push_str(&token.content),
            "image" => inline_text(token.children.as_deref().unwrap_or_default(), out),
            "softbreak" | "hardbreak" => out.push('\n'),
            _ => {}
        }
    }
}

struct Html<'a, 'c> {
    context: &'a mut Context<'c>,
    lang_prefix: &'a str,
    out: String,
}

impl Html<'_, '_> {
    fn xhtml(&self) -> bool {
        self.context.config.has(XHTML)
    }

    fn line_break(&self) -> &'static str {
        if self.xhtml() { "<br />\n" } else { "<br>\n" }
    }

    fn open_tag(&mut self, tokens: &[Token], i: usize, token: &Token) {
        let hidden_before = i > 0 && tokens.get(i - 1).is_some_and(|t| t.hidden);
        if token.block && token.nesting != -1 && hidden_before {
            self.out.push('\n');
        }
        self.out
            .push_str(if token.nesting == -1 { "</" } else { "<" });
        self.out.push_str(token.tag);
    }

    fn close_tag(&mut self, tokens: &[Token], i: usize, token: &Token) {
        if token.nesting == 0 && self.xhtml() {
            self.out.push_str(" /");
        }
        let mut new_line = token.block;
        if token.block
            && token.nesting == 1
            && let Some(next) = tokens.get(i + 1)
        {
            new_line = !(next.kind == "inline"
                || next.hidden
                || (next.nesting == -1 && next.tag == token.tag));
        }
        self.out.push_str(if new_line { ">\n" } else { ">" });
    }

    fn token(&mut self, tokens: &[Token], i: usize, token: &Token) {
        if !token.hidden {
            self.open_tag(tokens, i, token);
            attributes(attrs_of(token), &mut self.out);
            self.close_tag(tokens, i, token);
        }
    }

    fn image(&mut self, tokens: &[Token], i: usize, token: &Token) {
        if token.hidden {
            return;
        }
        let mut alt = String::new();
        inline_text(token.children.as_deref().unwrap_or_default(), &mut alt);
        let alt = Attr::Text(alt);
        self.open_tag(tokens, i, token);
        let attrs =
            attrs_of(token).map(|(name, value)| (name, if name == "alt" { &alt } else { value }));
        attributes(attrs, &mut self.out);
        self.close_tag(tokens, i, token);
    }

    fn list_item(&mut self, tokens: &[Token], i: usize, token: &Token) {
        self.token(tokens, i, token);
        let Meta::Checked(checked) = token.meta else {
            return;
        };
        self.out
            .push_str("<input class=\"task-list-item-checkbox\"");
        if !self.context.config.has(EDITABLE) {
            self.out.push_str(" disabled=\"\"");
        }
        self.out.push_str(" type=\"checkbox\"");
        if checked {
            self.out.push_str(" checked=\"\"");
        }
        self.out.push_str(if self.xhtml() { " />" } else { ">" });
        self.out.push(' ');
    }

    fn element(&mut self, start: &str, token: &Token, end: &str) {
        self.out.push_str(start);
        attributes(attrs_of(token), &mut self.out);
        self.out.push('>');
        if start.ends_with("<pre") {
            self.out.push_str("<code>");
        }
        escape_html(&token.content, &mut self.out);
        self.out.push_str(end);
    }

    fn fence(&mut self, token: &Token) -> Outcome<()> {
        let info = unescape_all(&token.info)?;
        let info = md_trim(&info);
        self.out.push_str("<pre><code");
        if info.is_empty() {
            attributes(attrs_of(token), &mut self.out);
        } else {
            let name = info.split(is_trim_char).next().unwrap_or("");
            let class = Attr::Text(format!("{}{name}", self.lang_prefix));
            attributes([("class", &class)], &mut self.out);
        }
        self.out.push('>');
        escape_html(&token.content, &mut self.out);
        self.out.push_str("</code></pre>\n");
        Ok(())
    }

    fn one(&mut self, tokens: &[Token], i: usize, token: &Token) -> Outcome<()> {
        self.context.watch.step()?;
        match token.kind {
            "text" => escape_html(&token.content, &mut self.out),
            "softbreak" if !self.context.config.has(BREAKS) => self.out.push('\n'),
            "softbreak" | "hardbreak" => self.out.push_str(self.line_break()),
            "html_inline" | "html_block" => self.out.push_str(&token.content),
            "code_inline" => self.element("<code", token, "</code>"),
            "code_block" => self.element("<pre", token, "</code></pre>\n"),
            "fence" => self.fence(token)?,
            "image" => self.image(tokens, i, token),
            "list_item_open" => self.list_item(tokens, i, token),
            _ => self.token(tokens, i, token),
        }
        Ok(())
    }

    fn inline(&mut self, tokens: &[Token]) -> Outcome<()> {
        for (i, token) in tokens.iter().enumerate() {
            self.one(tokens, i, token)?;
        }
        Ok(())
    }
}

pub fn render(tokens: &[Token], lang_prefix: &str, context: &mut Context<'_>) -> Outcome<String> {
    let mut html = Html {
        context,
        lang_prefix,
        out: String::new(),
    };
    for (i, token) in tokens.iter().enumerate() {
        if token.kind == "inline" {
            html.inline(token.children.as_deref().unwrap_or_default())?;
        } else {
            html.one(tokens, i, token)?;
        }
    }
    Ok(html.out)
}
