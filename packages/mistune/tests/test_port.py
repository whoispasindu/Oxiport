"""What the original tests do not cover: which code does the work, functions in Python, and changes."""

from __future__ import annotations

import _thread
import contextlib
import copy
import gc
import pickle
import sys
import threading
import time
import typing
import weakref

import pytest

import oxiport_mistune as port
from oxiport_mistune import _fast, _guard, _plan
from oxiport_mistune.renderers.markdown import MarkdownRenderer
from oxiport_mistune.renderers.rst import RSTRenderer
from oxiport_mistune.toc import add_toc_hook

PLUGINS = [name for name in port.plugins._plugins if name != "speedup"]
TEXT = "# a *b*\n\n- [ ] c[^1]\n- d\n\n| x |\n|---|\n| y |\n\n[^1]: note\n\n~~z~~ <b>&amp;</b> [l](javascript:x 't')\n"


@pytest.fixture(autouse=True)
def _rust_from_the_first_text(monkeypatch):
    monkeypatch.setattr(_plan, "_SHORT", 0)


class Shouting(port.HTMLRenderer):
    def heading(self, text, level, **attrs):
        return f"<h{level}!>{text}</h{level}>\n"


def is_fast(md: port.Markdown) -> bool:
    return _fast.convert(md, TEXT) is not None


@pytest.mark.parametrize(
    "options",
    [
        {},
        {"plugins": PLUGINS},
        {"plugins": PLUGINS, "renderer": "ast"},
        {"hard_wrap": True, "escape": False},
        {"renderer": MarkdownRenderer()},
        {"renderer": RSTRenderer()},
        {"renderer": Shouting(), "plugins": ["table", "footnotes"]},
    ],
)
def test_rust_does_the_work(options):
    assert is_fast(port.create_markdown(**options))


def test_rust_does_the_work_for_the_ready_made_object_and_the_table_of_contents():
    assert is_fast(port.html)
    md = port.create_markdown()
    add_toc_hook(md)
    assert is_fast(md)
    assert md.parse(TEXT)[1].env["toc_items"] == [(1, "toc_1", "a b")]


def test_python_does_what_rust_does_not_know():
    md = port.create_markdown()
    md.before_parse_hooks.append(lambda md, state: None)
    assert not is_fast(md)
    md = port.create_markdown()
    md.inline.register("wiki", r"\[\[(.+?)\]\]", lambda inline, m, state: m.end(), before="link")
    assert not is_fast(md)
    assert md("a [[b]] c") == "<p>a  c</p>\n"
    assert port.html("\ud800") == "<p>\ud800</p>\n"


def test_the_first_short_text_uses_the_original_code(monkeypatch):
    monkeypatch.setattr(_plan, "_SHORT", 400)
    md = port.create_markdown()
    assert [md("a *b*") for _ in range(3)] == ["<p>a <em>b</em></p>\n"] * 3
    assert is_fast(md)


def test_functions_get_the_same_arguments():
    calls = []

    class Recorder(port.HTMLRenderer):
        def link(self, *args, **kwargs):
            calls.append((args, list(kwargs.items())))
            return super().link(*args, **kwargs)

        def list(self, *args, **kwargs):
            calls.append((args, list(kwargs.items())))
            return super().list(*args, **kwargs)

        def linebreak(self, *args, **kwargs):
            calls.append((args, list(kwargs.items())))
            return super().linebreak()

    md = port.create_markdown(renderer=Recorder())
    assert md("3. [a](b 'c')  \n[d]\n\n[d]: e") == (
        '<ol start="3">\n<li><a href="b" title="c">a</a><br />\n<a href="e">d</a></li>\n</ol>\n'
    )
    assert calls == [
        (("a",), [("url", "b"), ("title", "c")]),
        ((), []),
        (("d",), [("url", "e"), ("title", None)]),
        ((calls[3][0][0],), [("depth", 0), ("ordered", True), ("start", 3)]),
    ]


def test_errors_of_functions_come_through():
    class Broken(port.HTMLRenderer):
        def codespan(self, text):
            raise LookupError(text)

    with pytest.raises(LookupError, match="x"):
        port.create_markdown(renderer=Broken())("a `x`")


@pytest.mark.parametrize("renderer", [port.HTMLRenderer, Shouting])
def test_a_language_that_is_only_a_blank(renderer):
    md = port.create_markdown(renderer=renderer())
    for text in ("```&nbsp;\nx\n```", "# a\n\n~~~ &#32;\nx"):
        with pytest.raises(IndexError, match="^list index out of range$"):
            md(text)


def test_functions_that_give_something_else_than_a_string():
    class Odd(port.HTMLRenderer):
        def strong(self, text):
            return None

        def emphasis(self, text):
            return "\udcff" + text

    md = port.create_markdown(renderer=Odd())
    assert md("a *b* ![*c*](d)") == '<p>a \udcffb <img src="d" alt="\udcffc" /></p>\n'
    with pytest.raises(TypeError, match="sequence item 1: expected str instance, NoneType found"):
        md("a **b** c")


def test_a_function_that_changes_the_object():
    class Changing(port.HTMLRenderer):
        def heading(self, text, level, **attrs):
            self.escape_enabled = level == 1
            md.after_render_hooks.append(lambda md, result, state: result + "!")
            return text + "\n"

    md = port.create_markdown(renderer=Changing())
    assert md('" <b>\n\n# a\n\n" <b>') == "<p>&quot; &lt;b&gt;</p>\na\n<p>&quot; &lt;b&gt;</p>\n!"


def test_a_renderer_that_uses_its_own_parser():
    class Nested(port.HTMLRenderer):
        def block_code(self, code, info=None):
            return md(code) if code else "end\n"

    md = port.create_markdown(renderer=Nested())
    text = ""
    for level in range(40):
        fence = "`" * (level + 3)
        text = f"{fence}\n{text}{fence}\n"
    assert md(text) == "end\n"


def test_changes_to_the_library(monkeypatch):
    md = port.create_markdown()
    assert md("*a*") == "<p><em>a</em></p>\n"
    monkeypatch.setattr(port.HTMLRenderer, "emphasis", lambda self, text: f"<i>{text}</i>")
    assert md("*a*") == "<p><i>a</i></p>\n"
    monkeypatch.undo()
    assert md("*a*") == "<p><em>a</em></p>\n"
    monkeypatch.setitem(vars(sys.modules["oxiport_mistune.inline_parser"]), "escape_url", lambda url: "x")
    assert md("<http://a>") == '<p><a href="x">http://a</a></p>\n'
    monkeypatch.undo()
    monkeypatch.setattr(sys.modules["oxiport_mistune.block_parser"], "len", lambda value: 1, raising=False)
    assert not is_fast(md)
    monkeypatch.undo()
    assert is_fast(md)
    assert md("[a](b\tc)") == "<p>[a](b\tc)</p>\n"
    monkeypatch.setattr(sys.modules["oxiport_mistune.helpers"], "ASCII_WHITESPACE", " \n")
    assert _fast.convert(md, "[a](b\tc)") is None


@pytest.mark.parametrize("name", ["SAFE_PROTOCOLS", "GOOD_DATA_PROTOCOLS"])
def test_changed_protocols(name):
    md = port.create_markdown()
    text = "[a](data:image/y)"
    setattr(md.renderer, name, ("x:", "data:image/y"))
    md(text)
    assert md(text) == '<p><a href="data:image/y">a</a></p>\n'
    setattr(md.renderer, name, ("x:",))
    assert md(text) == '<p><a href="#harmful-link">a</a></p>\n'
    setattr(md.renderer, name, None)
    with pytest.raises(TypeError, match="NoneType"):
        md(text)


def test_protocols_from_a_property():
    class Renderer(port.HTMLRenderer):
        found = ("x:", "y:")

        @property
        def SAFE_PROTOCOLS(self):
            return self.found

    md = port.create_markdown(renderer=Renderer())
    md("[a](y:1)")
    assert md("[a](y:1)") == '<p><a href="y:1">a</a></p>\n'
    md.renderer.found = ("x:",)
    assert md("[a](y:1)") == '<p><a href="#harmful-link">a</a></p>\n'


def test_a_function_that_changes_the_protocols():
    class Renderer(port.HTMLRenderer):
        def emphasis(self, text):
            self.SAFE_PROTOCOLS = (text,)
            return text

    md = port.create_markdown(renderer=Renderer())
    for _ in range(3):
        assert md("*y:* [a](y:1) *x:* [a](y:1)") == '<p>y: <a href="y:1">a</a> x: <a href="#harmful-link">a</a></p>\n'


def test_a_property_without_a_function_is_read_once():
    seen = []

    class Renderer(port.HTMLRenderer):
        @property
        def emphasis(self):
            seen.append(1)
            raise AttributeError

    md = port.create_markdown(renderer=Renderer())
    for _ in range(3):
        seen.clear()
        with pytest.raises(AttributeError, match="emphasis"):
            md("*a*")
        assert seen == [1]


def test_threads_that_share_a_new_object():
    interval = sys.getswitchinterval()
    sys.setswitchinterval(1e-6)
    results = []
    try:
        for _ in range(100):
            md = port.create_markdown(plugins=PLUGINS)
            threads = [threading.Thread(target=lambda md=md: results.append(md("a *b*"))) for _ in range(4)]
            for thread in threads:
                thread.start()
            for thread in threads:
                thread.join()
    finally:
        sys.setswitchinterval(interval)
    assert results == ["<p>a <em>b</em></p>\n"] * 400


def test_nothing_new_in_objects():
    md, other = port.create_markdown(), port.create_markdown()
    md(TEXT)
    assert dir(md) == dir(other)
    assert vars(md).keys() == vars(other).keys()
    assert vars(md.block).keys() == vars(other.block).keys()
    assert copy.deepcopy(port.BlockParser()).rules == md.block.rules
    clone = copy.deepcopy(md)
    assert clone(TEXT) == md(TEXT) == other(TEXT)
    clone.renderer.escape_enabled = False
    assert clone("<b>") != md("<b>")


def test_pickled_states():
    _, state = port.create_markdown(renderer="ast", plugins=PLUGINS).parse(TEXT)
    assert vars(pickle.loads(pickle.dumps(state))) == vars(state)


def test_a_state_with_references():
    state = port.BlockState()
    links = state.env["ref_links"]
    links["A"] = {"url": "/a", "label": "a"}
    result, same = port.create_markdown().parse("[a] [b]\n\n[b]: /b 'c'", state)
    assert same is state
    assert result == '<p><a href="/a">a</a> <a href="/b" title="c">b</a></p>\n'
    assert state.env["ref_links"] is links
    assert links == {"A": {"url": "/a", "label": "a"}, "B": {"url": "/b", "label": "b", "title": "c"}}


def link_attributes(tokens):
    for token in tokens:
        if token["type"] in ("link", "image"):
            yield token["attrs"]
        yield from link_attributes(token.get("children", []))


def test_uses_of_a_reference_share_its_texts():
    text = "[a] [b][a] ![a]\n\n> *[a]*\n\n[r(t)][a] x[^1]\n\n[^1]: [a]\n\n[a]: /address 'a title'\n"
    seen = []

    class Renderer(port.HTMLRenderer):
        def link(self, text, url, title=None):
            seen.append({"url": url, "title": title})
            return super().link(text, url, title)

        def image(self, text, url, title=None):
            seen.append({"url": url, "title": title})
            return super().image(text, url, title)

    tokens, state = port.create_markdown(renderer="ast", plugins=PLUGINS).parse(text)
    _, own_state = port.create_markdown(renderer=Renderer(), plugins=PLUGINS).parse(text)
    for found, env in ((list(link_attributes(tokens)), state.env), (seen, own_state.env)):
        assert len(found) == 6
        reference = env["ref_links"]["A"]
        assert reference == {"url": "/address", "label": "a", "title": "a title"}
        assert all(attrs["url"] is reference["url"] and attrs["title"] is reference["title"] for attrs in found)


def test_uses_of_an_abbreviation_share_its_title():
    text = "AB x AB *AB*\n\n- AB x[^1]\n\n[^1]: AB\n\n*[AB]: a title\n"
    seen = []

    class Renderer(port.HTMLRenderer):
        def abbr(self, text, title):
            seen.append(title)
            return text

    def titles(tokens):
        for token in tokens:
            if token["type"] == "abbr":
                yield token["attrs"]["title"]
            yield from titles(token.get("children", []))

    tokens, state = port.create_markdown(renderer="ast", plugins=PLUGINS).parse(text)
    own = Renderer()
    md = port.create_markdown(renderer=own, plugins=PLUGINS)
    own.register("abbr", Renderer.abbr)
    _, own_state = md.parse(text)
    for found, env in ((list(titles(tokens)), state.env), (seen, own_state.env)):
        assert len(found) == 5
        assert env["ref_abbrs"] == {"AB": "a title"}
        assert all(title is env["ref_abbrs"]["AB"] for title in found)


def test_given_references_keep_their_strings():
    state = port.BlockState()
    given = {"url": "".join(["/add", "ress"]), "label": "a", "title": "".join(["a ", "title"])}
    state.env["ref_links"]["A"] = given
    tokens, _ = port.create_markdown(renderer="ast").parse("[a] [a]", state)
    found = list(link_attributes(tokens))
    assert len(found) == 2
    assert all(attrs["url"] is given["url"] and attrs["title"] is given["title"] for attrs in found)


def test_objects_are_freed():
    md = port.create_markdown(plugins=PLUGINS, renderer=Shouting())
    md(TEXT)
    kept = weakref.ref(md), weakref.ref(md.block), weakref.ref(md.renderer)
    del md
    gc.collect()
    assert [each() for each in kept] == [None] * 3


@pytest.mark.parametrize("mark", ["> ", "- ", "*a **b ", "[", "![", "- > ", "((", ">! "])
def test_deep_nesting(mark):
    md = port.create_markdown(plugins=PLUGINS)
    assert "x" in md(mark * 3000 + "x")
    assert "x" in md("[a](" + "(" * 3000 + "x")


@pytest.mark.parametrize("text", ["> a\n- b\n", "- a\n> b\n", ">! a\n* b\n"])
@pytest.mark.parametrize("renderer", ["html", "ast"])
def test_quotes_and_lists_that_end_each_other(renderer, text):
    md = port.create_markdown(renderer=renderer, plugins=PLUGINS)
    assert is_fast(md)
    assert md(text * 20)
    with pytest.raises(RecursionError):
        md(text * 5000)


def test_threads():
    md = port.create_markdown(plugins=PLUGINS)
    expected, results = md(TEXT * 20), []
    threads = [threading.Thread(target=lambda: results.append(md(TEXT * 20))) for _ in range(8)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert results == [expected] * 8


@pytest.mark.parametrize("text", ["- a *b* `c` [d](e)\n" * 60_000, "&copy; " * 400_000, "&#99; " * 400_000])
def test_ctrl_c_stops_a_long_text(text):
    md = port.create_markdown(escape=False)
    start = time.perf_counter()
    md(text)
    whole = time.perf_counter() - start
    timer = threading.Timer(whole / 5, _thread.interrupt_main)
    with pytest.raises(KeyboardInterrupt):
        timer.start()
        for _ in range(20):
            md(text)
    timer.join()
    assert md("a") == "<p>a</p>\n"


def look_at_types() -> None:
    """Read hints and docstrings as tools do, for which Python adds names to modules and classes."""
    for name, module in list(sys.modules.items()):
        if name.partition(".")[0] == "oxiport_mistune":
            for value in (module, *vars(module).values()):
                if value is module or isinstance(value, type):
                    with contextlib.suppress(Exception):
                        typing.get_type_hints(value)
                    getattr(value, "__doc__", None)


def slow_check(*arguments: object) -> bool:
    raise AssertionError("checked again")


def test_looking_at_types_is_no_change(monkeypatch):
    md = port.create_markdown()
    look_at_types()
    assert is_fast(md)
    monkeypatch.setattr(_guard, "_has_new_names", slow_check)
    monkeypatch.setattr(_guard, "is_same", slow_check)
    assert is_fast(md)
    monkeypatch.undo()
    monkeypatch.setattr(port.core, "len", lambda value: 0, raising=False)
    assert not is_fast(md)
