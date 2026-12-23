"""Tests of what is special in the port. Every expected result is that of the original code inside the package."""

from __future__ import annotations

import copy
import json
import logging
import sys
import threading
from collections.abc import Callable
from typing import Any

import pytest
from lxml import etree, html

import oxiport_trafilatura as trafilatura
from oxiport_trafilatura import _core, _fast, downloads, htmlprocessing, main_extractor, settings, xml

TEXT = "This sentence is long enough to be taken for the real text of a page, and it even has a comma. "
ARTICLE = f"""<html><head><title>A title</title></head><body>
<nav class="menu"><a href="/">Home</a></nav>
<article class="post-content"><h1>A heading</h1><p>{TEXT * 2}<b>bold</b> and <a href="/link">a link</a>.</p>
<ul><li>One item</li><li>Another <i>item</i></li></ul><img src="/picture.jpg" alt="A picture">
<table><tr><th>Name</th><th>Size</th></tr><tr><td>x</td><td>1</td></tr></table>
<pre><code>x = 1
y = 2</code></pre><blockquote>{TEXT}</blockquote><p>{TEXT}</p></article>
<div id="comments"><div class="comment"><p>{TEXT}</p></div></div>
<footer>Copyright</footer></body></html>"""
FORMATS = ["txt", "markdown", "csv", "json", "html", "xml", "xmltei"]
EVERYTHING = {"include_formatting": True, "include_images": True, "include_links": True, "url": "https://a.org/b/"}

Call = Callable[[], Any]


def page_of(content: str, attributes: str = "") -> str:
    return f"<html><head><title>T</title></head><body><article{attributes}>{content}</article></body></html>"


class Calls:
    """Counts how often Rust and the original code did the work."""

    def __init__(self, monkeypatch: pytest.MonkeyPatch):
        self.monkeypatch, self.rust, self.python, self.real = monkeypatch, 0, 0, _fast.extract
        monkeypatch.setattr(_fast, "extract", self.extract)

    def extract(self, *arguments: Any) -> Any:
        found = self.real(*arguments)
        self.rust += found is not None
        self.python += found is None
        return found

    def original(self, call: Call) -> Any:
        with self.monkeypatch.context() as patch:
            patch.setattr(_fast, "is_unchanged", lambda: False)
            return call()

    def check(self, call: Call, rust: int = 1, python: int = 0) -> Any:
        self.rust = self.python = 0
        found = call()
        assert (self.rust, self.python) == (rust, python)
        assert found == self.original(call)
        return found


@pytest.fixture
def calls(monkeypatch: pytest.MonkeyPatch) -> Calls:
    return Calls(monkeypatch)


def dump(element: Any) -> Any:
    if element is None:
        return None
    nodes = [(node.tag, node.text, node.tail, node.attrib.items()) for node in element.iter()]
    return type(element), nodes


@pytest.mark.parametrize("output_format", FORMATS)
@pytest.mark.parametrize("options", [{}, EVERYTHING, {"fast": True}, {"favor_precision": True}, {"favor_recall": True}])
def test_formats(calls: Calls, output_format: str, options: dict[str, Any]):
    found = calls.check(lambda: trafilatura.extract(ARTICLE, output_format=output_format, **options))
    assert "comma" in found


def test_trees(calls: Calls):
    def bodies() -> Any:
        document = trafilatura.bare_extraction(ARTICLE, **EVERYTHING)
        return dump(document.body), dump(document.commentsbody), document.text, document.comments

    calls.check(bodies)


def test_input_tree_stays_the_same(calls: Calls):
    tree = html.fromstring(ARTICLE)
    before = etree.tostring(tree)
    calls.check(lambda: trafilatura.extract(tree))
    assert etree.tostring(tree) == before


@pytest.mark.parametrize(
    "page",
    [
        f"<html><body><p>{TEXT}</p>\n</body>\n</html>",
        f"<html><body><select class='story'>{TEXT * 4}<option>x</option></select></body></html>",
        f"<html><body><article><p>{TEXT * 3}</p><p></p><p>&nbsp;</p></article></body></html>",
    ],
)
def test_root_of_the_body(calls: Calls, page: str):
    calls.check(lambda: dump(trafilatura.bare_extraction(page, favor_precision=True).body))


@pytest.mark.parametrize(
    ("content", "is_read"),
    [
        ("&#13;&amp;", True),
        ("\x01", False),
        ("\ufffe", False),
        ("&#11;", False),
        ("&#1114112;", False),
        ("&nbsp;", False),
        ("&", False),
        ("<b", False),
        ('<b {a}=""/>', False),
        ("<{a}b/>", False),
        ("<!-- a -->", False),
        ("<?a?>", False),
        ("<b>" * 210 + "</b>" * 210, False),
        ("</p></p></p>", False),
    ],
)
def test_source(content: str, is_read: bool):
    options = _fast._options(settings.Extractor(), None)
    source = f"<html><body><p>{TEXT}{content}</p></body></html>"
    found = _core.extract(source, _fast.HELPERS, wanted=(True, True, True), **options)
    assert (found is not None) is is_read


@pytest.mark.parametrize("place", ["text", "tail"])
def test_empty_texts(calls: Calls, place: str):
    tree = html.fromstring(page_of(f"<p>{TEXT * 2}</p><pre><span></span></pre><p>{TEXT * 2}</p>"))
    setattr(tree.find(".//span"), place, "")
    calls.check(lambda: trafilatura.extract(tree), 0, 1)


def test_namespaces(calls: Calls):
    page = f'<html xmlns="http://www.w3.org/1999/xhtml"><body><p>{TEXT * 3}</p></body></html>'
    calls.check(lambda: trafilatura.extract(page))
    tree = etree.fromstring(page, html.XHTMLParser())
    calls.check(lambda: trafilatura.extract(tree), 0, 1)


def test_repeated_attributes(calls: Calls):
    page = f"<html><body><p class='a' class='b'>{TEXT * 3}</p></body></html>"
    tree = etree.fromstring(page, html.XHTMLParser(recover=True))
    calls.check(lambda: trafilatura.extract(tree))
    calls.check(lambda: trafilatura.extract(tree, output_format="xml"), 0, 1)


def test_deep_page(calls: Calls):
    calls.check(lambda: trafilatura.extract(page_of("<div>" * 230 + TEXT * 3 + "</div>" * 230)), 0, 1)
    calls.check(lambda: trafilatura.extract(page_of("<div>" * 150 + TEXT * 3 + "</div>" * 150)))


def test_changed_functions(calls: Calls, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(main_extractor, "handle_table", lambda *_: None)
    assert "Name" not in trafilatura.extract(ARTICLE)
    monkeypatch.undo()
    assert "Name" in trafilatura.extract(ARTICLE)


def test_changed_tag_lists(calls: Calls):
    settings.MANUALLY_CLEANED.append("ul")
    try:
        assert "One item" not in trafilatura.extract(ARTICLE)
        assert calls.rust == 0
    finally:
        settings.MANUALLY_CLEANED.remove("ul")
    settings.MANUALLY_CLEANED.append(settings.MANUALLY_CLEANED.pop(0))
    try:
        assert "One item" in calls.check(lambda: trafilatura.extract(ARTICLE))
    finally:
        settings.MANUALLY_CLEANED.insert(0, settings.MANUALLY_CLEANED.pop())


def test_changed_sets_and_methods(calls: Calls, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setitem(htmlprocessing.REND_TAG_MAPPING, "strong", "#i")
    assert not _fast.is_unchanged()
    monkeypatch.undo()
    assert _fast.is_unchanged()
    monkeypatch.setattr("oxiport_trafilatura.readability_lxml.Document.summary", lambda _: "")
    assert not _fast.is_unchanged()
    monkeypatch.undo()
    monkeypatch.setattr("oxiport_trafilatura.readability_lxml.Candidate.__init__", lambda *_: None)
    assert not _fast.is_unchanged()
    monkeypatch.undo()
    monkeypatch.setattr("builtins._", "the last result of an interactive session", raising=False)
    assert _fast.is_unchanged()


def test_debug_log(caplog: pytest.LogCaptureFixture):
    with caplog.at_level(logging.DEBUG, logger="trafilatura"):
        assert trafilatura.extract(ARTICLE)
    assert {"trafilatura.main_extractor", "trafilatura.external"} <= {record.name for record in caplog.records}


def test_link_warnings(calls: Calls, caplog: pytest.LogCaptureFixture):
    page = page_of(f"<p>{TEXT * 3}<a>a link without a target</a></p>")

    def messages() -> Any:
        caplog.clear()
        found = trafilatura.extract(page, include_links=True, output_format="markdown")
        return found, [(record.name, record.getMessage()) for record in caplog.records]

    calls.check(messages)


@pytest.mark.parametrize(
    ("options", "rust"),
    [
        ({"include_images": 1}, 0),
        ({"url": "http://[bad"}, 1),
        ({"prune_xpath": "//h1"}, 1),
        ({"include_comments": False, "include_tables": False}, 1),
    ],
)
def test_options(calls: Calls, options: dict[str, Any], rust: int):
    calls.check(lambda: trafilatura.extract(ARTICLE, **options), rust, 1 - rust)


def test_size_limit(calls: Calls):
    config = settings.use_config()
    config.set("DEFAULT", "MAX_TREE_SIZE", "2")
    calls.check(lambda: trafilatura.extract(ARTICLE, config=config))


@pytest.mark.parametrize("size", [3, 100])
def test_deduplication(calls: Calls, size: int):
    page = page_of(f"<h1>x</h1><p>{TEXT * 2}</p><p>Another text.</p>" * 3)

    def texts() -> Any:
        cache = trafilatura.deduplication.LRUCache(maxsize=size)
        found = [trafilatura.extract(page, deduplicate=cache) for _ in range(5)]
        return found, list(cache.cache.items())

    found, _ = calls.check(texts, 5)
    assert found[0]
    assert size == 3 or not found[-1]


def test_large_spans(calls: Calls):
    row = "<tr><td colspan='99999999999999999999'>a</td><td rowspan='-1'>b</td><td colspan='x'>c</td></tr>"
    page = page_of(f"<p>{TEXT * 3}</p><table>{row * 3}</table>")
    for output_format in FORMATS:
        calls.check(lambda name=output_format: trafilatura.extract(page, output_format=name))


def test_embedded_json(calls: Calls):
    article = json.dumps({"@type": "Article", "articleBody": TEXT * 4})
    page = f"<html><head><script type='application/ld+json'>{article}</script></head><body><p>x</p></body></html>"
    assert "comma" in calls.check(lambda: trafilatura.extract(page))


@pytest.mark.parametrize("error", [KeyboardInterrupt, MemoryError, SystemExit])
def test_interrupts(monkeypatch: pytest.MonkeyPatch, error: type[BaseException]):
    def stop(*_: Any) -> None:
        raise error

    monkeypatch.setattr(_fast.HELPERS, "urljoin", stop)
    if error is MemoryError:
        assert trafilatura.extract(ARTICLE, **EVERYTHING)
    else:
        with pytest.raises(error):
            trafilatura.extract(ARTICLE, **EVERYTHING)


def test_threads():
    pages = [ARTICLE.replace("heading", f"heading {number}") for number in range(40)]
    expected = [trafilatura.extract(page) for page in pages]
    results: list[Any] = [None] * len(pages)

    def work(start: int) -> None:
        for place in range(start, len(pages), 4):
            results[place] = trafilatura.extract(pages[place])

    threads = [threading.Thread(target=work, args=(start,)) for start in range(4)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert results == expected


def test_names():
    assert trafilatura.__version__ == "2.4.0"
    assert downloads.LOGGER.name == "trafilatura.downloads"
    assert "trafilatura" not in sys.modules or sys.modules["trafilatura"] is not trafilatura
    assert copy.copy(xml.Part("a", [], None)).write() == "a"
