"""Compares the port with the original on random documents, options, renderers and changes."""

from __future__ import annotations

import importlib
import json
import random
import re
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest

import oxiport_mistune as port
from oxiport_mistune import _plan

FIXTURES = Path(__file__).parent / "upstream" / "tests" / "fixtures"
EXAMPLES = [example["markdown"] for example in json.loads((FIXTURES / "commonmark.json").read_text("utf-8"))]
for _path in sorted(FIXTURES.glob("*.txt")):
    EXAMPLES += [part for part in re.split(r"`{20,}|\n\.\n", _path.read_text("utf-8")) if part.strip()]
PLUGINS = [name for name in port.plugins._plugins if name != "speedup"]
NESTED = ["table.table_in_quote", "table.table_in_list", "math.math_in_quote", "math.math_in_list"]
LETTERS = [
    *" \t\n\\`*_{}[]()#+-.!|<>&;:\"'~=^$/abAB19xhé\u00a0\u2003ß",
    "\r",
    "\0",
    "\x0b",
    "\x1c",
    "\u2028",
    "𝒳",
    "İ",
    "٣",
]
PIECES = [
    *["* ", "- ", "+ ", "1. ", "2) ", "10. ", "> ", ">", ">! ", "    ", "\t", "# ", "## x ##", "***", "---", "==="],
    *["```", "~~~", "```py\n", "\n\n", "\n", "  \n", "\\\n", "**", "__", "*", "_", "`", "``", "\\*", "\\"],
    *["[a]", "[a]: /u 't'\n", "[a]: <x y>\n", "[^1]", "[^1]: note\n", "[^n]: x\n    y\n\n    z\n", "[^n]"],
    *["![", "](", "]", "[", '](/u "t")', "](<a b>)", "<b>", "<div>", "</div>\n", "<a href='x'>", "</a>", "<!-- c -->"],
    *["<!--", "<?x", "?>", "<![CDATA[", "]]>", "<!X y>", "<pre>", "</pre>", "<x y=z w='q' v=\"r\">", "&amp;", "&#35;"],
    *["&copy;", "&nope;", "<http://a.b>", "<m@x.org>", "http://a.b/c.", "|a|b|\n|-|:-:|\n|1|2|\n", "a|b\n-|-:\n1|2\n"],
    *[
        "~~x~~",
        "~~",
        "==m==",
        "^^i^^",
        "^2^",
        "~2~",
        "$x$",
        "$$x$$",
        "$$\nx\n$$\n",
        "$`a`$",
        "[漢字(kan ji)]",
        "[漢(k)][a]",
    ],
    *[">! s !<", "term\n: def\n", "\n:   d\n\n    e\n", "*[HT]: Hyper\n", "*[HTML]: Hyper 'T'\n", "HTML", "- [ ] t\n"],
    *['id="toc_1"', "[a](javascript:x)", "foo", "bar baz", "word word\n", "- - x", "  ", "      code\n", "T\n---\n"],
]
KINDS = [
    *[
        "text",
        "emphasis",
        "strong",
        "link",
        "image",
        "codespan",
        "linebreak",
        "softbreak",
        "inline_html",
        "paragraph",
        "heading",
    ]
]
KINDS += [
    *[
        "blank_line",
        "thematic_break",
        "block_text",
        "block_code",
        "block_quote",
        "block_html",
        "list",
        "list_item",
        "table_cell",
        "abbr",
    ]
]
COUNTED = [
    (lambda count: "[" + "a" * count + "]: /u\n", (998, 999, 1000)),
    (lambda count: "[" + "a" * count + "](/u)", (998, 999, 1000)),
    (lambda count: "[^" + "a" * count + "]", (499, 500, 501)),
    (lambda count: "&" + "a" * count + ";", (31, 32, 33)),
    (lambda count: "&#" + "3" * count + ";", (2, 7, 8)),
    (lambda count: "<" + "a" * count + ":b>", (1, 2, 32, 33)),
    (lambda count: "<a@" + "b" * count + ".c>", (62, 63, 64)),
    (lambda count: "1" * count + ". a\n", (8, 9, 10)),
    (lambda count: "#" * count + " a\n", (5, 6, 7)),
    (lambda count: "\\" * count, (1, 2, 3, 4, 5)),
    (lambda count: "```&#" + str(count) + ";\nx\n```\n", (13, 32, 65, 160)),
    (lambda count: "*" * count, (3, 4, 5, 6)),
    (lambda count: "[a](" + "(" * count + "b" + ")" * count + ")", (19, 20, 21, 32, 33)),
    (lambda count: "*" * count + "a" + "*" * count, (39, 40, 41, 42)),
    (lambda count: "> " * count + "a\n", (19, 20, 21)),
    (lambda count: "- " * count + "a\n", (19, 20, 21)),
    (lambda count: "*a " * count + "b" + "*" * count, (19, 20, 21)),
]
STARTS = ["***", "===", "# a", "```\nx\n```", "~~~\ny", "> a", "- a", "1. a", "[a]: /u", "<div>", "<!--", "a\n: b"]
STARTS += [": b", "|a|\n|-|\n|b|", "a|b\n-|-\n1|2", "$$x$$", "$$\nx\n$$", ">! a", "[^1]: n", "*[HT]: b", "foo", "```"]
MARKERS = [
    "*",
    "_",
    "**",
    "__",
    "`",
    "``",
    "~~",
    "==",
    "^^",
    "^",
    "~",
    "$",
    "[",
    "]",
    "(",
    ")",
    "<",
    ">",
    "![",
    "!<",
    ">!",
    "|",
    "&",
]


@pytest.fixture(autouse=True)
def _rust_from_the_first_text(monkeypatch):
    monkeypatch.setattr(_plan, "_SHORT", 0)


def make_edge(source: random.Random) -> str:
    """A place where the original counts something, such as spaces, letters or backslashes."""
    way = source.random()
    if way < 0.3:
        make, counts = source.choice(COUNTED)
        return make(source.choice(counts))
    if way < 0.65:
        blanks = source.choice(["", " " * source.randint(0, 8), "\t", " \t", "   \t"])
        tail = source.choice(["", " ", "\t", " x", "\\", "\x0b", "\u00a0"])
        return "\n" * source.randint(0, 2) + blanks + source.choice(STARTS) + tail + "\n"
    mark = source.choice(MARKERS)
    words = source.choices(["a", " ", "", "\n", ".", "é", "\u00a0", "b c", "_", "1"], k=4)
    middle = "\\" * source.choice([0, 0, 1, 2, 3, 4]) + source.choice([mark, mark, mark * 2, ""])
    return words[0] + mark + words[1] + middle + words[2] + source.choice([mark, mark[::-1], ""]) + words[3]


def make_text(source: random.Random) -> str:
    if source.random() < 0.25:
        return "".join(make_edge(source) for _ in range(source.randint(1, 5)))
    if source.random() < 0.3:
        text = "".join(source.choices(EXAMPLES, k=source.randint(1, 3)))
    else:
        text = "".join(
            source.choice(PIECES if source.random() < 0.75 else LETTERS) for _ in range(source.randint(1, 25))
        )
    for _ in range(source.choice([0, 0, 1, 3])):
        place = source.randint(0, len(text))
        text = text[:place] + source.choice(PIECES + LETTERS) + text[place + source.randint(0, 3) :]
    return text


def make_renderer(library: ModuleType, options: dict[str, Any]) -> Any:
    """A renderer with some functions in Python, which remembers how it was called."""
    source = random.Random(options["seed"])
    body: dict[str, Any] = {}

    def add(name: str, way: str) -> None:
        def method(self: Any, *args: Any, **attrs: Any) -> Any:
            self.calls.append((name, args, list(attrs.items())))
            if way == "raises" and len(self.calls) > 5:
                raise LookupError(name)
            if way == "changes":
                self.escape_enabled = not self.escape_enabled
            if way == "odd" and len(self.calls) % 4 == 0:
                return source.choice([None, "\ud800"])
            if way == "original":
                return getattr(library.HTMLRenderer, name)(self, *args, **attrs)
            return f"<{name} {sorted(attrs)}>{args[0] if args else ''}"

        body[name] = method

    way = source.choice(["original", "original", "own", "own", "raises", "changes", "odd"])
    for name in source.sample(KINDS, source.choice([1, 2, 5])):
        if way != "original" or name in vars(library.HTMLRenderer):
            add(name, way)
    allowed = source.choice([None, True, ("javascript:",), ["data:"]])
    renderer = type("Renderer", (library.HTMLRenderer,), body)(source.random() < 0.5, allowed)
    renderer.calls = []
    return renderer


def make(library: ModuleType, options: dict[str, Any]) -> Any:
    name, renderer = library.__name__, options["renderer"]
    if renderer in ("markdown", "rst"):
        module = importlib.import_module(f"{name}.renderers.{renderer}")
        renderer = {"markdown": "MarkdownRenderer", "rst": "RSTRenderer"}[renderer]
        renderer = getattr(module, renderer)()
    elif renderer == "own":
        renderer = make_renderer(library, options)
    plugins = [*options["plugins"], *(f"mistune.plugins.{each}" for each in options["nested"])]
    md = library.create_markdown(options["escape"], options["hard_wrap"], renderer, plugins)
    md.block.max_nested_level = md.inline.max_nested_level = options["levels"]
    if options["toc"]:
        importlib.import_module(f"{name}.toc").add_toc_hook(md, *options["toc"])
    return md


def choose(source: random.Random) -> dict[str, Any]:
    plugins = source.choice([[], ["strikethrough", "footnotes", "table"], PLUGINS, source.sample(PLUGINS, 4)])
    return {
        "renderer": source.choice(["html", "html", "html", "ast", "ast", "markdown", "rst", "own", "own"]),
        "plugins": source.sample(plugins, len(plugins)),
        "nested": source.sample(NESTED, 2) if source.random() < 0.2 else [],
        "escape": source.choice([True, False, None]),
        "hard_wrap": source.random() < 0.2,
        "levels": source.choice([20, 20, 20, 6, 2, 1]),
        "toc": source.choice([None, None, None, (1, 3), (2, 6)]),
        "seed": source.random(),
        "change": source.choice([None, None, *CHANGES]),
        "has_state": source.random() < 0.4,
    }


def _more_rules(md: Any) -> None:
    md.block.rules.insert(0, "block_html")


def _fewer_rules(md: Any) -> None:
    md.inline.rules.pop(2)
    md.block.list_rules.pop(2)


def _other_pattern(md: Any) -> None:
    md.block.specification["atx_heading"] = r"^(?P<atx_1>=)(?P<atx_2>.*)$"


def _own_rule(md: Any) -> None:
    md.inline.register("ys", "y+", lambda inline, m, state: state.append_token({"type": "softbreak"}) or m.end())


def _own_hook(md: Any) -> None:
    md.after_render_hooks.append(lambda md, result, state: result * 2)


def _more_notes(md: Any) -> None:
    md.use(importlib.import_module(type(md).__module__.partition(".")[0]).import_plugin("footnotes"))


CHANGES = [_more_rules, _fewer_rules, _other_pattern, _own_rule, _own_hook, _more_notes]


def describe(value: Any) -> str:
    return re.sub(r" at 0x\w+", "", repr(value).replace("oxiport_mistune", "mistune"))


def results(library: ModuleType, options: dict[str, Any], texts: list[str]) -> list[str]:
    md = make(library, options)
    found = []
    for number, text in enumerate(texts):
        if number == 1 and options["change"]:
            options["change"](md)
        try:
            if options["has_state"]:
                result, state = md.parse(text)
                found.append(describe((result, vars(state))))
            else:
                found.append(describe(md(text)))
        except Exception as error:
            found.append(describe(error))
        found.append(describe(getattr(md.renderer, "calls", None)))
    return found


@pytest.mark.parametrize("seed", range(20))
def test_random_documents(original: ModuleType, seed: int):
    source = random.Random(seed)
    for _ in range(500):
        options = choose(source)
        texts = [make_text(source) for _ in range(2)]
        texts.append(texts[0])
        assert results(port, options, texts) == results(original, options, texts), (options, texts)


def test_the_examples_of_the_original(original: ModuleType):
    for plugins in ([], PLUGINS):
        for renderer in ("html", "ast"):
            mine = port.create_markdown(renderer=renderer, plugins=plugins)
            other = original.create_markdown(renderer=renderer, plugins=plugins)
            for text in EXAMPLES:
                assert mine(text) == other(text), text


def test_the_longest_labels(original: ModuleType):
    pairs = [(library.html, library.create_markdown(renderer="ast", plugins=PLUGINS)) for library in (port, original)]
    for count in (498, 499, 500, 501, 997, 998, 999, 1000):
        for label in ("a" * count, "é" * count, "a" + "\\]" * (count // 2), "\\a" * count):
            for use in ("[{}]", "[x][{}]", "![x][{}]", "[{}][]", "[{}](/v)", "[^{}]"):
                text = f"[{label}]: /u 't'\n\n{use.format(label)}\n\n[^{label}]: note\n"
                assert [convert(text) for convert in pairs[0]] == [convert(text) for convert in pairs[1]], text
