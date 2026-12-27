"""Compares the port with the original on random documents, options and changes."""

from __future__ import annotations

import copy
import importlib
import random
import re
import xml.etree.ElementTree as etree
from collections.abc import Callable
from types import ModuleType
from typing import Any

import pytest

import oxiport_markdown as port

WORDS = [
    "word",
    "foo",
    "Bar",
    "é",
    "日本",
    "1.",
    "http://a.b/c?d=e&f=g",
    "me@x.org",
    "HTML",
    "snake_case_word",
    "\u00a0",
]
MARKS = [
    *["*", "**", "***", "_", "__", "`", "``", "\\", "\\*", "[", "]", "](", "![", "<", ">", '"', "&", "&amp;", "&#65;"],
    *[
        "  \n",
        "\n",
        " ",
        "\t",
        "|",
        "[^1]",
        "[foo]",
        "[foo][bar]",
        '[a](b "t")',
        "[a](<b c>)",
        "![i](j)",
        "<http://a.b>",
    ],
    *["<me@x.org>", "<b>", "</b>", "<!-- c -->", "<!--", "-->", "<div>", "</div>", "{: #id .cls k='v' }", "{: .c }"],
    *["[TOC]", "---", "...", "[[Wiki]]", "\x02", "\x03", "\x02wzxhzdk:0\x03", "\r", "\x0c", "\u2028", "\0"],
]
LINES = [
    *["# {}", "## {} ##", "### {} {{: #x }}", "{}\n===", "{}\n---", "* * *", "* {}\n* {}", "- {}\n\n    {}\n- {}"],
    *[
        "1. {}\n2. {}\n\n    * {}",
        "> {}\n> {}",
        "> * {}",
        "    {}\n\n    {}",
        "[foo]: http://x.y 'T'",
        "[bar]: <u v>\n  (T)",
    ],
    *[
        "```python\n{}\n```",
        '~~~ {{ .py .x #i k=v hl_lines="1" }}\n{}\n~~~',
        "```\n{}",
        "a | b\n--- | :-:\n{} | {}\n{}",
    ],
    *["[^1]: {}\n\n    {}", "[^a]: {}", "*[HTML]: Hyper", '*[foo]: "x" <', "{}\n:   {}\n\n    {}", "{}\n\n: {}\n: {}"],
    *[
        '!!! note "T"\n    {}\n\n    {}',
        "!!! a b\n    {}",
        "<div>\n{}\n</div>",
        '<div markdown="1">\n{}\n\n* {}\n</div>',
    ],
    *[
        '<p markdown="span">{}</p>',
        "<pre>{}\n\n{}</pre>",
        "<!-- {}\n\n{} -->",
        "<?php {} ?>",
        "<!--->{}",
        "[TOC]",
        "{}\n{{: .c }}",
    ],
    *["Title: {}\n\n{}", "///Footnotes Go Here///", "<hr>{}", "</div>", "{}"],
]
PIECES = {
    "emphasis": ["*", "**", "***", "_", "__", "a", "b", " ", "  \n", ".", "é", "`c`", "[*](d)", "\\*", "<b>"],
    "code": ["`", "``", "```", "a", "\\", " ", "*", "b"],
    "tags": [
        "<b>",
        "</b>",
        "<i>",
        "</I >",
        "<!-- c -->",
        "\n<!-- d -->",
        "\n",
        "\n\n",
        "x",
        "<br>",
        "<a",
        "</",
        "<!--",
    ],
    "footnotes": [
        "[^1]",
        "[^2]",
        "[^1]: a",
        "\n\n",
        "\n    ",
        "\n\n    [^2]: b",
        "    [^a]: /u",
        "[^a]",
        "[a]: /v",
        "[a]",
    ],
    "abbreviations": ["*[C++]: d\n\n", "*[.NET]: e\n\n", "C++", ".NET", "x", " ", "+", "é", "*", "\n"],
    "attributes": ["# h ", "{:", "{", "::", "}", ":", " ", "#a", ".b", "c=d", "hidden", "\n", "*em*", "\n\n"],
    "headers": ["# a ", "\n\n", "<b", "<", "&", "\\>", "*e*", "`<c>`", "[TOC]", "-", '[l](u "a>b")', "[^1]"],
}
EXTENSIONS = [
    *["abbr", "admonition", "attr_list", "codehilite", "def_list", "extra", "fenced_code", "footnotes", "legacy_attrs"],
    *["legacy_em", "md_in_html", "meta", "nl2br", "sane_lists", "smarty", "tables", "toc", "wikilinks"],
]
CONFIGS: dict[str, dict[str, list[Any]]] = {
    "codehilite": {"linenums": [True, None], "css_class": ["hl"], "use_pygments": [True, False], "lang_prefix": ["l-"]},
    "fenced_code": {"lang_prefix": ["lang-", '"<']},
    "footnotes": {
        "PLACE_MARKER": ["word"],
        "UNIQUE_IDS": [True],
        "BACKLINK_TEXT": ["^", "&lt;"],
        "SUPERSCRIPT_TEXT": ["({})", "{{}}"],
        "BACKLINK_TITLE": ["Back %d", "Back {}"],
        "SEPARATOR": ["-", "x"],
        "USE_DEFINITION_ORDER": [False],
    },
    "toc": {
        "marker": ["", "word"],
        "title": ["Contents", "<b>"],
        "anchorlink": [True],
        "permalink": [True, "#", ""],
        "permalink_leading": [True],
        "baselevel": [2, "3"],
        "separator": ["_"],
        "toc_depth": [2, "2-3"],
    },
    "tables": {"use_align_attribute": [True]},
    "abbr": {"glossary": [{"word": "W", "foo": "F <"}]},
}


def inline(rng: random.Random) -> str:
    return "".join(
        rng.choice(rng.choice((WORDS, MARKS))) + rng.choice(("", "", " ")) for _ in range(rng.randint(1, 10))
    )


def document(rng: random.Random) -> str:
    blocks = []
    for _ in range(rng.randint(1, 6)):
        line = rng.choice(LINES)
        blocks.append(line.format(*(inline(rng) for _ in range(4))))
    return rng.choice(("\n\n", "\n\n", "\n")).join(blocks)


def options(rng: random.Random) -> dict[str, Any]:
    names = rng.choice(([], ["extra"], ["extra", "toc"], rng.sample(EXTENSIONS, rng.randint(1, 8))))
    configs = {
        name: {key: rng.choice(values) for key, values in CONFIGS[name].items() if rng.random() < 0.3}
        for name in names
        if name in CONFIGS
    }
    found: dict[str, Any] = {"extensions": names, "extension_configs": configs}
    if rng.random() < 0.3:
        found["output_format"] = rng.choice(("html", "xhtml"))
    if rng.random() < 0.15:
        found["tab_length"] = rng.choice((1, 2, 3, 8))
    return found


def call(function: Callable[..., Any], *arguments: Any, **named: Any) -> tuple[str, Any]:
    try:
        return "result", function(*arguments, **copy.deepcopy(named))
    except Exception as error:
        return type(error).__name__, str(error).replace("oxiport_markdown", "markdown")


def elements(root: etree.Element | None) -> list[Any]:
    if root is None:
        return []
    return [
        (each.tag, list(each.attrib.items()), type(each.text).__name__, each.text, each is not root and each.tail)
        for each in root.iter()
    ]


def state(md: Any) -> dict[str, Any]:
    """Everything that a conversion leaves in an object."""
    found = {
        "lines": md.lines,
        "stash": [html if isinstance(html, str) else elements(html) for html in md.htmlStash.rawHtmlBlocks],
        "references": list(md.references.items()),
        "root": elements(md.parser.root),
        "toc": [getattr(md, name, None) for name in ("toc", "toc_tokens", "Meta")],
    }
    for number, extension in enumerate(md.registeredExtensions):
        for name in ("footnotes", "footnote_order", "found_refs", "used_refs", "last_refs", "unique_prefix", "abbrs"):
            found[f"{number} {name}"] = getattr(extension, name, None)
    return found


def compare(original: ModuleType, rng: random.Random, settings: dict[str, Any], change: Callable | None = None) -> None:
    mine, theirs = (call(module.Markdown, **settings) for module in (port, original))
    assert mine[0] == theirs[0]
    if mine[0] != "result":
        assert mine == theirs
        return
    objects = mine[1], theirs[1]
    for _ in range(rng.randint(1, 3)):
        if change is not None:
            change(port, objects[0])
            change(original, objects[1])
        source = document(rng)
        results = [call(md.convert, source) for md in objects]
        assert results[0] == results[1], (settings, source)
        if results[0][0] != "result":
            return
        assert state(objects[0]) == state(objects[1]), (settings, source)
        if rng.random() < 0.7:
            for md in objects:
                md.reset()


@pytest.mark.parametrize("seed", range(12))
def test_random_documents(original: ModuleType, seed: int):
    rng = random.Random(seed)
    for _ in range(60):
        compare(original, rng, options(rng))


@pytest.mark.parametrize("pieces", PIECES.values(), ids=PIECES)
def test_dense_markup(original: ModuleType, pieces: list[str]):
    rng = random.Random(pieces[0])
    for _ in range(400):
        settings, source = options(rng), "".join(rng.choice(pieces) for _ in range(rng.randint(2, 30)))
        if rng.random() < 0.5:
            settings = {"extensions": ["extra", "toc"]}
        assert call(port.markdown, source, **settings) == call(original.markdown, source, **settings), (
            settings,
            source,
        )


@pytest.mark.parametrize("seed", range(4))
def test_same_options_again(original: ModuleType, seed: int):
    rng = random.Random(seed)
    several = [options(rng) for _ in range(6)]
    for _ in range(150):
        settings, source = rng.choice(several), document(rng)
        assert call(port.markdown, source, **settings) == call(original.markdown, source, **settings), (
            settings,
            source,
        )


def _module(library: ModuleType, name: str) -> ModuleType:
    return importlib.import_module(f"{library.__name__}.{name}")


def add_tree_step(library: ModuleType, md: Any) -> None:
    class Step(_module(library, "treeprocessors").Treeprocessor):
        def run(self, root: etree.Element) -> None:
            for element in root.iter("p"):
                element.set("size", str(len(element)))

    md.treeprocessors.register(Step(md), "step", 15)


def add_text_step(library: ModuleType, md: Any) -> None:
    class Step(_module(library, "preprocessors").Preprocessor):
        def run(self, lines: list[str]) -> list[str]:
            return [line.replace("word", "**word**") for line in lines]

    md.preprocessors.register(Step(md), "step", 25)


def add_pattern(library: ModuleType, md: Any) -> None:
    class Strike(_module(library, "inlinepatterns").InlineProcessor):
        def handleMatch(self, m: re.Match[str], data: str) -> tuple[etree.Element, int, int]:
            element = etree.Element("del")
            element.text = m.group(1)
            return element, m.start(0), m.end(0)

    md.inlinePatterns.register(Strike(r"o(.*?)o", md), "strike", 175)


def remove_html(_: ModuleType, md: Any) -> None:
    if "html_block" in md.preprocessors:
        md.preprocessors.deregister("html_block")
        md.inlinePatterns.deregister("html")


def change_letters(_: ModuleType, md: Any) -> None:
    md.ESCAPED_CHARS.append("%")
    md.block_level_elements.remove("div") if "div" in md.block_level_elements else None


def change_settings(_: ModuleType, md: Any) -> None:
    md.set_output_format("html")
    md.stripTopLevelTags = False
    md.references["foo"] = ("/r", 'R"')


@pytest.mark.parametrize(
    "change", [add_tree_step, add_text_step, add_pattern, remove_html, change_letters, change_settings]
)
def test_changed_objects(original: ModuleType, change: Callable):
    rng = random.Random(change.__name__)
    for _ in range(40):
        compare(original, rng, options(rng), change)


@pytest.mark.parametrize(
    ("module", "path", "value"),
    [
        ("inlinepatterns", "LinkInlineProcessor.RE_TITLE_CLEAN", re.compile("x")),
        ("blockprocessors", "OListProcessor.SIBLING_TAGS", ["ol"]),
        ("blockprocessors", "HashHeaderProcessor.RE", re.compile(r"(?:^|\n)(?P<level>#)(?P<header>.+?)#*(?:\n|$)")),
        ("postprocessors", "RawHtmlPostprocessor.isblocklevel", lambda self, html: False),
        ("extensions.toc", "unique", lambda id, ids: "same"),
        ("extensions.footnotes", "FootnoteExtension.makeFootnoteId", lambda self, id: f"note-{id}"),
        ("serializers", "_escape_attrib_html", lambda text: "!"),
        ("core", "Markdown.doc_tag", "p"),
    ],
)
def test_changed_classes(original: ModuleType, monkeypatch: pytest.MonkeyPatch, module: str, path: str, value: Any):
    rng = random.Random(path)
    several = [{}, {"extensions": ["extra", "toc"], "output_format": "html"}, options(rng)]
    source = "# a\n\n1. b [c](d 'e')\n\n* <b>f</b>[^1]\n\n[^1]: g\n\n<div>h</div>"

    def check() -> None:
        for settings in several * 3:
            for text in (source, document(rng)):
                assert call(port.markdown, text, **settings) == call(original.markdown, text, **settings), text

    check()
    with monkeypatch.context() as patch:
        for library in (port, original):
            *owner, name = path.split(".")
            target = getattr(_module(library, module), owner[0]) if owner else _module(library, module)
            patch.setattr(target, name, value)
        check()
    check()
