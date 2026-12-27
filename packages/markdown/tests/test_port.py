"""Tests of what the port adds: the Rust code does the work, and the original code what is left."""

from __future__ import annotations

import copy
import gc
import io
import logging
import pickle
import sys
import threading
import timeit
import weakref
from importlib.metadata import version
from pathlib import Path

import pytest

import oxiport_markdown as port
from oxiport_markdown import _reuse, _setup
from oxiport_markdown.extensions import footnotes, toc
from oxiport_markdown.treeprocessors import Treeprocessor

DOCUMENT = """# Title {: #top }

A *b* **c** `d` [e](f "g") ![h](i) <http://a.b> &amp; <b>j</b>[^1]

[TOC]

* k
* l

    1. m

Name | Size
---- | ---:
n    | 1

```python
x = 1
```

[^1]: o
"""


def test_versions():
    assert port.__oxiport_version__ == version("oxiport-markdown")
    assert port.__version__ == "3.11.5"


@pytest.mark.parametrize(
    "extensions",
    [[], ["extra"], ["extra", "toc", "admonition", "sane_lists", "nl2br", "codehilite"], ["legacy_em"], ["tables"]],
)
def test_rust_does_everything(extensions: list[str]):
    md = port.Markdown(extensions=extensions)
    setup = _setup.find_setup(md)
    assert md.convert(DOCUMENT).startswith("<h1")
    assert setup.is_whole
    assert _setup.find_setup(md) is setup


def test_result():
    html = port.markdown(DOCUMENT, extensions=["extra", "toc"])
    assert '<h1 id="top">Title</h1>' in html
    assert '<a href="f" title="g">e</a> <img alt="h" src="i" />' in html
    assert '<div class="toc">\n<ul>\n<li><a href="#top">Title</a></li>' in html
    assert '<td style="text-align: right;">1</td>' in html
    assert '<code class="language-python">x = 1\n</code>' in html
    assert '<li id="fn:1">' in html


def test_state_after_a_conversion():
    md = port.Markdown(extensions=["toc", "footnotes"])
    md.convert(DOCUMENT)
    assert [token["name"] for token in md.toc_tokens] == ["Title {: #top }"]
    assert md.parser.root.tag == "div"
    assert md.parser.root[0].tag == "h1"
    assert md.parser.root is md.parser.root
    md.reset()
    assert md.toc == ""


@pytest.mark.parametrize("change", [copy.copy, copy.deepcopy, lambda md: pickle.loads(pickle.dumps(md))])
def test_copies(change):
    md = port.Markdown(extensions=["extra", "toc"])
    expected = md.convert(DOCUMENT)
    other = change(md)
    assert other.parser.root[0].tag == "h1"
    assert other.reset().convert(DOCUMENT) == expected
    assert _setup.find_setup(md) is not None
    assert port.Markdown(extensions=["extra", "toc"]).convert(DOCUMENT) == expected


def test_objects_are_used_again():
    options = {"extensions": ["footnotes"], "extension_configs": {"footnotes": {"UNIQUE_IDS": True}}}
    results = {port.markdown("a[^1]\n\n[^1]: b", **options) for _ in range(6)}
    assert len(results) == 1
    template, md = _reuse.take(options)
    assert template is not None
    assert md is not None
    _reuse.give_back(template, md)


def test_step_of_a_program_runs_once():
    calls = []

    class Step(Treeprocessor):
        def run(self, root):
            calls.append(root.tag)

    for priority in (25, 15, 5):
        md = port.Markdown()
        md.treeprocessors.register(Step(md), "step", priority)
        assert md.convert("*a*") == "<p><em>a</em></p>"
    assert calls == ["div"] * 3


def test_own_slugify():
    calls = []

    def slugify(value, separator):
        calls.append(value)
        return "x"

    html = port.markdown("# a\n\n# b", extensions=[toc.TocExtension(slugify=slugify)])
    assert html == '<h1 id="x">a</h1>\n<h1 id="x_1">b</h1>'
    assert calls == ["a", "b"]


def test_extension_objects():
    extension = footnotes.FootnoteExtension(PLACE_MARKER="HERE")
    html = port.markdown("a[^1]\n\nHERE\n\nb\n\n[^1]: c", extensions=[extension])
    assert html.index("footnote-backref") < html.index("<p>b</p>")


@pytest.mark.parametrize(
    ("source", "expected"),
    [("", ""), (" \n", ""), (b"*a*", "<p>b'<em>a</em>'</p>"), ("<!----->", "<!----->"), ("a\0", "<p>a\0</p>")],
)
def test_unusual_text(source: str, expected: str):
    assert port.markdown(source) == expected


def test_half_a_surrogate_pair():
    assert port.markdown("*\ud800*") == "<p><em>\ud800</em></p>"


@pytest.mark.parametrize("piece", ["> ", "*a ", "[", "`", "<", "<!--", "&", "\\", "[a](", "* ", "    * a\n", "</div>"])
def test_long_text(piece: str):
    assert isinstance(port.markdown(piece * 3000), str)


def test_deep_nesting():
    html = port.markdown("\n".join("    " * depth + "* x" for depth in range(300)))
    assert html.count("<li>") > 50


def test_little_room_on_the_stack():
    limit = sys.getrecursionlimit()
    depth = 0
    frame = sys._getframe()
    while frame:
        depth, frame = depth + 1, frame.f_back
    sys.setrecursionlimit(depth + 150)
    try:
        assert port.markdown("*a*") == "<p><em>a</em></p>"
    finally:
        sys.setrecursionlimit(limit)


def test_debug_messages(caplog: pytest.LogCaptureFixture):
    with caplog.at_level(logging.DEBUG, "MARKDOWN"):
        for _ in range(3):
            port.markdown("a", extensions=["toc"])
    messages = [record.message for record in caplog.records]
    assert sum(message.startswith("Successfully loaded extension") for message in messages) == 3


def test_threads():
    expected = port.markdown(DOCUMENT, extensions=["extra", "toc"])
    wrong = []

    def work() -> None:
        for _ in range(200):
            if port.markdown(DOCUMENT, extensions=["extra", "toc"]) != expected:
                wrong.append(1)

    threads = [threading.Thread(target=work) for _ in range(6)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert not wrong


def test_files(tmp_path: Path):
    source, target = tmp_path / "a.md", tmp_path / "a.html"
    source.write_text("*é*", encoding="utf-8")
    port.markdownFromFile(input=str(source), output=str(target))
    assert target.read_text(encoding="utf-8") == "<p><em>é</em></p>"
    output = io.BytesIO()
    port.markdownFromFile(input=io.BytesIO("*é*".encode()), output=output)
    assert output.getvalue() == "<p><em>é</em></p>".encode()


@pytest.mark.parametrize("extensions", [[], ["extra", "toc"], ["fenced_code", "codehilite"], ["footnotes", "abbr"]])
@pytest.mark.parametrize("is_used", [False, True])
def test_objects_do_not_stay(extensions: list[str], is_used: bool):
    found = []
    for _ in range(8):
        md = port.Markdown(extensions=extensions)
        if is_used:
            md.convert("# a\n\nb[^1]\n\n    c\n\n[^1]: d")
        found.append(weakref.ref(md))
    del md
    gc.collect()
    assert [each() for each in found] == [None] * len(found)


@pytest.mark.parametrize("cls", [port.Markdown, type("Own", (port.Markdown,), {})])
def test_what_is_known_stays_hidden(cls: type):
    md = cls()
    before = vars(md).keys()
    md.convert("a")
    assert vars(md).keys() == before
    assert not any("oxiport" in name for name in dir(md))
    for protocol in range(5):
        state = md.__reduce_ex__(protocol)[2]
        assert state == vars(md)
    assert copy.copy(md).convert("*b*") == "<p><em>b</em></p>"


def test_stars_that_are_ignored_inside_words():
    md = port.Markdown()
    md.delimiters.add("*", "strong,em", smart=True)
    assert md.convert("a*b*c _*d*_ _*e") == "<p>a*b*c <em><em>d</em></em> _*e</p>"


def test_rust_works_again_after_the_original_code():
    md = port.Markdown()
    md.convert("`a` [b](c) [d\n\n" + "> " * 60 + "*e* `f` [g")
    assert _setup.Setup(md).names.count("") == 0


@pytest.mark.parametrize("tags", ["<b>", "".join(f"<x{number}>" for number in range(3_000))])
def test_many_comments_in_a_tag(tags: str):
    source = f"{tags}\n" + "<!-- c -->\n" * 20_000 + "</b>"
    start = timeit.default_timer()
    assert port.markdown(source).count("<!-- c -->") == 20_000
    assert timeit.default_timer() - start < 10


@pytest.mark.parametrize(
    ("piece", "extensions"),
    [("<!--", []), ("<?", []), ("<![CDATA[", []), ("&", []), ("Tom & Jerry ", []), ("&#x", [])],
)
def test_time_grows_with_the_length(piece: str, extensions: list[str]):
    def seconds(size: int) -> float:
        text = "a " + piece * (size // len(piece))
        return min(timeit.repeat(lambda: port.markdown(text, extensions=extensions), number=1, repeat=3))

    assert seconds(200_000) < 12 * max(seconds(50_000), 0.004)


def test_many_attributes():
    names = " ".join(f"k{number}=v .c{number}" for number in range(20_000))
    start = timeit.default_timer()
    html = port.markdown(f"p\n{{: {names} }}", extensions=["attr_list"])
    assert timeit.default_timer() - start < 10
    assert html.startswith('<p class="c0 c1 ') or html.startswith('<p k0="v" class="c0 c1 ')
    assert html.count("=") == 20_001
