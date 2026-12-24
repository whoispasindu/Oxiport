"""Random documents, settings and rules, compared with the original."""

from __future__ import annotations

import random
from typing import Any

import pytest

import oxiport_markdown_it

PIECES = [
    *("a", "b", "foo", " ", " ", " ", "  ", "\n", "\n", "\n\n", "\t", "\r\n", "\0", "*", "**", "_", "~~", "~"),
    *("`", "```", "~~~\n", "\n```\n", "#", "## ", ">", "> ", "- ", "* ", "1. ", "2) ", "[", "]", "(", ")", "![", "]("),
    *("<", ">", "</", "/>", "=", "---", "***", "|", ":-", "-:", "\\", "!", '"', "'", "&", ";", "&amp;", "&#x41;"),
    *("&#0;", "%", "%C3%A9", ":", "//", "http://", "mailto:", "javascript:", "a@b.com", "xn--", "xn--maana-pta", "."),
    *("...", "????", ",,", "+-", "--", "(c)", "(TM)", "é", "ẞ", "ſ", "\u00a0", "\u3000", "😀", "“", "。"),
    *("<!--", "-->", "<?", "?>", "<!D ", "<![CDATA[", "]]>", "<div>", "</div>", "<a href=x>", "</a>", "<pre>"),
    *("[x] ", "[ ] ", "[!NOTE]", "[foo]: /url 't'\n", "[foo]", "\n| a | b |\n|:-|-:|\n", "http://[::1]:8/", "@Höst"),
]
RULES = sorted({name for rules in oxiport_markdown_it.MarkdownIt().get_all_rules().values() for name in rules})
NAMES = [
    "html",
    "typographer",
    "xhtmlOut",
    "breaks",
    "store_labels",
    "tasklists",
    "alerts",
    "tasklists_editable",
    "strikethrough_single_tilde",
    "inline_definitions",
]


def document(rng: random.Random) -> str:
    text = "".join(rng.choice(PIECES) for _ in range(rng.randint(0, 40)))
    if rng.random() < 0.3:
        prefix = ("", "> ", "- ", "  ", "    ", "1. ", "\t")
        text = "\n".join(rng.choice(prefix) + line for line in text.split("\n"))
    return text


def outcome(md: Any, call: str, text: str) -> tuple[Any, ...]:
    env: dict[str, Any] = {}
    try:
        found = getattr(md, call)(text, env)
    except Exception as error:
        return type(error).__name__, str(error)
    if isinstance(found, list):
        found = [token.as_dict(as_upstream=False) for token in found]
    return found, env


@pytest.mark.parametrize("start", [0, 1000, 2000])
def test_random_documents(original: Any, start: int) -> None:
    for seed in range(start, start + 500):
        rng = random.Random(seed)
        preset = rng.choice(["commonmark", "default", "zero", "gfm-like2"])
        options: dict[str, Any] = {name: rng.random() < 0.6 for name in NAMES if rng.random() < 0.3}
        options["linkify"] = False
        if rng.random() < 0.1:
            options["maxNesting"] = rng.choice([0, 1, 3, 30, 1000])
        md = [lib.MarkdownIt(preset, options) for lib in (original, oxiport_markdown_it)]
        if rng.random() < 0.3:
            method, names = rng.choice(["enable", "disable"]), rng.sample(RULES, 5)
            for each in md:
                getattr(each, method)(names, True)
        for call in ("render", "parse", "renderInline", "parseInline"):
            text = document(rng)
            assert outcome(md[1], call, text) == outcome(md[0], call, text), (seed, call, text)
