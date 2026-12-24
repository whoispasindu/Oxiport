"""Programs that change an object or give it parts of their own, compared with the original."""

from __future__ import annotations

import importlib
import itertools
import re
import xml.etree.ElementTree as etree
from typing import Any

import pytest

import oxiport_markdown

CODE = "```python\nx\n```\n\n<script>a</script>\n\n```python\ny\n```\n\n    z"
HIGHLIGHT = ["fenced_code", "codehilite"]


def sub(library: Any, name: str) -> Any:
    """A module of one of the two libraries."""
    return importlib.import_module(f"{library.__name__}.{name}")


def outcome(function: Any, library: Any) -> Any:
    try:
        return function(library)
    except Exception as error:
        return type(error).__name__, str(error)


def preprocessor(library: Any, function: Any, priority: int = 15, remove: tuple[str, ...] = ()) -> Any:
    """An extension with a preprocessor, without some others."""

    class Step(sub(library, "preprocessors").Preprocessor):
        def run(self, lines: list[str]) -> list[str]:
            return function(self.md, lines)

    class Own(library.Extension):
        def extendMarkdown(self, md: Any) -> None:
            md.preprocessors.register(Step(md), "own", priority)
            for name in remove:
                md.preprocessors.deregister(name)

    return Own()


def footnote_method(name: str, late: bool) -> Any:
    def change(library: Any) -> Any:
        extension = sub(library, "extensions.footnotes").FootnoteExtension()
        md = library.Markdown(extensions=[extension])
        if late:
            md.convert("a[^1]\n\n[^1]: b")
            md.reset()
        method = getattr(extension, name)
        setattr(extension, name, lambda *arguments, **options: method(*arguments, **options) and "note-x")
        return md.convert("q[^1] w[^1]\n\n[^1]: n")

    return change


def parser_method(name: str, times: int) -> Any:
    def change(library: Any) -> Any:
        md = library.Markdown()
        for _ in range(times):
            md.convert("x")
            md.reset()
        method = getattr(md.parser, name)
        setattr(md.parser, name, lambda first, *rest: calls.append(name) or method(first, *rest))
        calls: list[str] = []
        return md.convert("- a\n\nb"), calls

    return change


def parser_part(name: str, times: int) -> Any:
    def change(library: Any) -> Any:
        md = library.Markdown()
        for _ in range(times):
            md.convert("x")
            md.reset()
        if name == "state":
            state = sub(library, "blockparser").State
            md.parser.state = type("Own", (state,), {"isstate": lambda self, name: name == "list"})()
        else:
            md.parser.blockprocessors = sub(library, "util").Registry()
            paragraph = sub(library, "blockprocessors").ParagraphProcessor(md.parser)
            md.parser.blockprocessors.register(paragraph, "paragraph", 10)
        return md.convert("- a\n\nb")

    return change


def output_format(name: str, source: str) -> Any:
    def change(library: Any) -> Any:
        md = library.Markdown(extensions=["attr_list"])
        md.output_format = name
        return md.convert(source)

    return change


def serializer(library: Any) -> Any:
    md = library.Markdown(extensions=["attr_list"])
    md.serializer = sub(library, "serializers").to_html_string
    return md.convert("a *b*{: compact } ![v](a.mp4){: checked }")


def own_serializer(library: Any) -> Any:
    md = library.Markdown()
    md.serializer = lambda root: "<div>" + etree.tostring(root, encoding="unicode") + "</div>"
    return md.convert("a <b `c`> <i title='x  \ny'>")


def without_unescape(library: Any) -> Any:
    md = library.Markdown()
    md.treeprocessors.deregister("unescape")
    return md.convert('a \\* <b title="\\*">x</b>')


def renamed_inline(library: Any) -> Any:
    md = library.Markdown()
    md.treeprocessors.deregister("inline")
    md.treeprocessors.register(sub(library, "treeprocessors").InlineProcessor(md), "mine", 20)
    return md.convert('![a *b* `c`](d "`e`") <b `c`>')


def own_prettify(library: Any) -> Any:
    class Own(sub(library, "treeprocessors").Treeprocessor):
        def run(self, root: Any) -> None:
            root.set("class", "own")

    md = library.Markdown(extensions=["toc"])
    md.treeprocessors.register(Own(md), "prettify", 2)
    return md.convert("# a"), md.toc


def stored_heading(space: str) -> Any:
    def change(library: Any) -> Any:
        def run(md: Any, lines: list[str]) -> list[str]:
            return ["# T " + md.htmlStash.store(f"<i>x{space}y</i>")]

        md = library.Markdown(extensions=["toc", preprocessor(library, run)])
        return md.convert("x"), md.toc_tokens

    return change


def stored_twice(library: Any) -> Any:
    def run(md: Any, lines: list[str]) -> list[str]:
        return [md.htmlStash.store(md.htmlStash.store("<div>x</div>"))]

    return library.markdown("x", extensions=[preprocessor(library, run)])


def without_line(library: Any) -> Any:
    md = library.Markdown()
    md.block_level_elements.remove("hr")
    return md.convert("a\n\n<hr>\n\nb")


def not_normalized(source: str, *extensions: str) -> Any:
    def change(library: Any) -> Any:
        md = library.Markdown(extensions=list(extensions))
        md.preprocessors.deregister("normalize_whitespace")
        return md.convert(source), md.lines

    return change


def no_preprocessors(library: Any) -> Any:
    md = library.Markdown()
    for name in ("normalize_whitespace", "html_block"):
        md.preprocessors.deregister(name)
    return md.convert("a\nb"), md.lines


def empty_abbreviation(library: Any) -> Any:
    return library.markdown("ab c", extensions=["abbr"], extension_configs={"abbr": {"glossary": {"": "x"}}})


def text(source: str, *extensions: str) -> Any:
    return lambda library: library.markdown(source, extensions=list(extensions))


CHANGES = {
    **{
        f"{name}-{late}": footnote_method(name, late)
        for name in ("makeFootnoteId", "makeFootnoteRefId", "get_separator", "getConfig")
        for late in (False, True)
    },
    **{
        f"{name}-{times}": parser_method(name, times)
        for name in ("parseDocument", "parseBlocks", "parseChunk")
        for times in (0, 1)
    },
    **{f"{name}-{times}": parser_part(name, times) for name in ("state", "blockprocessors") for times in (0, 1)},
    "html": output_format("html", "a *b*{: hidden } *c*{: compact }"),
    "html5": output_format("html5", "![v](a.mp4){: checked }"),
    "serializer": serializer,
    "own serializer": own_serializer,
    "without unescape": without_unescape,
    "renamed inline": renamed_inline,
    "own prettify": own_prettify,
    "heading with a no-break space": stored_heading("\xa0"),
    "heading with a wide space": stored_heading("\u2003"),
    "stored twice": stored_twice,
    "without hr": without_line,
    "no preprocessors": no_preprocessors,
    "own digits": not_normalized("\x02٢\x03"),
    "unknown block": not_normalized("\x02wzxhzdk:0\x03"),
    "own placeholder": not_normalized("\x02klzzwxh:&p;", "extra"),
    "plain": not_normalized("a\tb\r\nc"),
    "empty abbreviation": empty_abbreviation,
    "cdata in cdata": text("x <![CDATA[a <![CDATA[b]]>"),
    "letters after cdata": text("x <![CDATA[a]]>abcdé <![CDATA[a]]>é"),
    "comment that starts with an end": text("a <!-- b <!-->x <!-- c -->"),
    "empty id in a heading": text("# H[^1]{: id}\n\n[^1]: x", "footnotes", "attr_list", "toc"),
}


@pytest.mark.parametrize("name", CHANGES)
def test_change(original: Any, name: str):
    for _ in range(3):
        assert outcome(CHANGES[name], oxiport_markdown) == outcome(CHANGES[name], original)


def formatter(library: Any, calls: list[Any]) -> Any:
    html = pytest.importorskip("pygments.formatters").HtmlFormatter

    class Own(html):
        def format(self, tokens: Any, file: Any) -> None:
            calls.append(type(self).__name__)
            super().format(tokens, file)

    return Own


@pytest.mark.parametrize("extensions", [HIGHLIGHT, ["codehilite"]])
def test_own_formatter_runs_once(original: Any, extensions: list[str]):
    seen = []
    for library in (oxiport_markdown, original):
        calls: list[Any] = []
        configs = {"codehilite": {"pygments_formatter": formatter(library, calls)}}
        seen.append((library.markdown(CODE, extensions=extensions, extension_configs=configs), len(calls)))
    assert seen[0] == seen[1]


def test_formatter_sees_the_state(original: Any):
    html = pytest.importorskip("pygments.formatters").HtmlFormatter
    seen: list[list[Any]] = []

    class Own(html):
        def format(self, tokens: Any, file: Any) -> None:
            seen[-1].append((md.htmlStash.html_counter, len(md.lines)))
            super().format(tokens, file)

    for library in (oxiport_markdown, original):
        md = library.Markdown(extensions=HIGHLIGHT, extension_configs={"codehilite": {"pygments_formatter": Own}})
        seen.append([])
        md.convert(CODE)
    assert seen[0] == seen[1]
    assert len(seen[0]) == 3


@pytest.mark.parametrize("error", [KeyboardInterrupt, TimeoutError, SystemExit])
@pytest.mark.parametrize("extensions", [HIGHLIGHT, ["codehilite"]])
def test_interrupted_highlighting(monkeypatch: pytest.MonkeyPatch, error: type, extensions: list[str]):
    """What a signal handler raises while Pygments works must get out, although the next try would succeed."""
    html = pytest.importorskip("pygments.formatters").HtmlFormatter
    count = itertools.count()
    format_ = html.format

    def once(self: Any, *arguments: Any) -> None:
        if next(count) == 0:
            raise error("now")
        format_(self, *arguments)

    monkeypatch.setattr(html, "format", once)
    with pytest.raises(error, match="now"):
        oxiport_markdown.markdown(CODE, extensions=extensions)


def test_highlighting_is_not_repeated(monkeypatch: pytest.MonkeyPatch):
    """The steps before one that Rust can not do stay as they are."""
    fence = importlib.import_module("oxiport_markdown.extensions.codehilite").CodeHilite
    calls: list[str] = []
    html = pytest.importorskip("pygments.formatters").HtmlFormatter
    format_ = html.format
    monkeypatch.setattr(html, "format", lambda self, *arguments: calls.append("") or format_(self, *arguments))
    assert fence is not None
    oxiport_markdown.markdown("```python\nx\n```\n\n<script>a</script>\n\n&#", extensions=HIGHLIGHT)
    assert len(calls) == 1


@pytest.mark.parametrize(
    ("module", "name", "make"),
    [
        (
            "extensions.toc",
            "UnescapeTreeprocessor",
            lambda old: type("Own", (old,), {"unescape": lambda s, t: t.replace("a", "U")}),
        ),
        ("htmlparser", "htmlparser.starttagopen", lambda old: re.compile("<[b-z]|</>")),
    ],
)
def test_changed_names(original: Any, monkeypatch: pytest.MonkeyPatch, module: str, name: str, make: Any):
    seen = []
    for library in (oxiport_markdown, original):
        holder = sub(library, module)
        *path, last = name.split(".")
        for part in path:
            holder = getattr(holder, part)
        with monkeypatch.context() as patch:
            library.markdown("# a", extensions=["toc"])
            patch.setattr(holder, last, make(getattr(holder, last)))
            seen.append(library.markdown("# a\n\n<aside>\n\nb\n\n</aside>", extensions=["toc"]))
    assert seen[0] == seen[1]
