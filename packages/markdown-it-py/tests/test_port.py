"""What the Rust code does, when it leaves the work to Python, and every mistake that was found."""

from __future__ import annotations

import contextlib
import importlib
import logging
import sys
import threading
import typing
from typing import Any

import pytest

import oxiport_markdown_it as port
from oxiport_markdown_it import MarkdownIt, _fast, _guard
from oxiport_markdown_it.common import utils
from oxiport_markdown_it.renderer import RendererHTML
from oxiport_markdown_it.rules_block import state_block
from oxiport_markdown_it.token import Token

TEXT = """# A *title*

- [x] one [link](/a "t")
- ![two **b**](b.png)

> [!NOTE]
> "quoted" -- (c)...

| a | b |
|:--|--:|
| `\\|` | <http://é.com/ä> |

```py x
1 < 2
```
[r]
[r]: http://ドメイン.jp 'T'
"""


def is_fast(md: MarkdownIt, text: str = "a *b*") -> bool:
    return _fast.render(md, text, {}, False) is not None


@pytest.mark.parametrize("preset", ["commonmark", "default", "zero", "js-default"])
def test_presets_are_done_by_rust(preset: str) -> None:
    md = MarkdownIt(preset)
    for _ in range(3):
        assert is_fast(md, TEXT)
        assert _fast.parse(md, TEXT, {}, False) is not None
        assert _fast.render(md, TEXT, {}, True) is not None


@pytest.mark.parametrize("preset", ["commonmark", "default", "gfm-like", "gfm-like2"])
@pytest.mark.parametrize("typographer", [False, True])
def test_like_the_original(original: Any, preset: str, typographer: bool) -> None:
    options = {"typographer": typographer, "linkify": False, "store_labels": True, "inline_definitions": True}
    theirs, ours = original.MarkdownIt(preset, options), MarkdownIt(preset, options)
    for call in ("render", "renderInline"):
        assert getattr(ours, call)(TEXT) == getattr(theirs, call)(TEXT)
    for call in ("parse", "parseInline"):
        envs: list[dict[str, Any]] = [{}, {}]
        found = [token.as_dict(as_upstream=False) for token in getattr(ours, call)(TEXT, envs[0])]
        assert found == [token.as_dict(as_upstream=False) for token in getattr(theirs, call)(TEXT, envs[1])]
        assert envs[0] == envs[1]


def test_tokens_are_real_tokens() -> None:
    token = MarkdownIt().parse("# a")[0]
    assert type(token) is Token
    assert token == Token("heading_open", "h1", 1, map=[0, 1], markup="#", block=True)


@pytest.mark.parametrize("item", ["1. \n", "+ \n", "* ", "1)"])
def test_an_empty_item_does_not_interrupt_a_paragraph(item: str) -> None:
    assert MarkdownIt().render("a\n" + item).startswith("<p>a\n")


@pytest.mark.parametrize(
    "text",
    ["a\r\nb\rc\0d", "a\ud800b", "[\udfff](x)", "😀 *é* \u3000# x", "[ẞ]\n\n[ss]: /u", "[K]: /k\n\n[k]"],
)
def test_odd_characters(original: Any, text: str) -> None:
    for preset in ("commonmark", "default"):
        assert outcome(MarkdownIt(preset), text) == outcome(original.MarkdownIt(preset), text)


def outcome(md: Any, text: str) -> tuple[str, Any]:
    try:
        return "ok", md.render(text)
    except Exception as error:
        return type(error).__name__, str(error)


def test_references_are_written_to_env() -> None:
    env: dict[str, Any] = {"references": {"A": {"href": "/x", "title": ""}}}
    assert is_fast(MarkdownIt())
    html = MarkdownIt().render("[a] [b]\n\n[b]: /y\n[a]: /z", env)
    assert html == '<p><a href="/x">a</a> <a href="/y">b</a></p>\n'
    assert env["references"]["B"] == {"title": "", "href": "/y", "map": [2, 3]}
    assert env["duplicate_refs"] == [{"title": "", "href": "/z", "label": "A", "map": [3, 4]}]


@pytest.mark.parametrize("env", [{"references": {"A": 1}}, {"references": {"A": {"href": 1, "title": ""}}}])
def test_an_odd_env_is_left_to_python_untouched(env: dict[str, Any]) -> None:
    md = MarkdownIt()
    assert _fast.render(md, "[b]: /y\n\n[a]", env, False) is None
    assert list(env["references"]) == ["A"]


@pytest.mark.parametrize("unit", ["> ", "- ", "[", "![", "*", "[a](", "![![", "> - "])
@pytest.mark.parametrize("nesting", [20, 100_000])
def test_deep_nesting_does_not_crash(unit: str, nesting: int) -> None:
    md = MarkdownIt("commonmark", {"maxNesting": nesting})
    for count in (99, 3000):
        with contextlib.suppress(RecursionError):
            md.render(unit * count + "x")


def test_small_stack() -> None:
    results: list[str] = []

    def work() -> None:
        for unit in ("> ", "- ", "[", "![", "[a]("):
            results.append(MarkdownIt("default").render(unit * 90 + "x"))

    threading.stack_size(256 * 1024)
    try:
        thread = threading.Thread(target=work)
        thread.start()
        thread.join()
    finally:
        threading.stack_size(0)
    assert len(results) == 5


def test_a_custom_render_rule_is_used() -> None:
    md = MarkdownIt()
    md.add_render_rule("em_open", lambda self, tokens, idx, options, env: "<i>")
    assert not is_fast(md)
    assert _fast.parse(md, "a", {}, False) is not None
    assert md.render("*a*") == "<p><i>a</em></p>\n"


def test_highlight_is_called() -> None:
    md = MarkdownIt("commonmark", {"highlight": lambda code, lang, attrs: f"<pre>{lang}</pre>"})
    assert md.render("```x\n1\n```") == "<pre>x</pre>\n"


def _rule(state: Any, silent: bool) -> bool:
    return False


@pytest.mark.parametrize(
    "change",
    [
        lambda md: setattr(md, "validateLink", lambda url: False),
        lambda md: setattr(md, "normalizeLink", str.upper),
        lambda md: md.inline.ruler.push("mine", _rule),
        lambda md: md.block.ruler.before("table", "mine", _rule),
        lambda md: md.block.ruler.at("hr", md.block.ruler.__rules__[4].fn, {"alt": ["paragraph"]}),
        lambda md: md.inline.add_terminator_char("é"),
        lambda md: setattr(md, "options", dict(md.options)),
        lambda md: md.options.__setitem__("html", 1),
    ],
)
def test_changed_instances_are_left_to_python(change: Any) -> None:
    md = MarkdownIt()
    change(md)
    assert _fast.parse(md, "a", {}, False) is None


def test_subclasses_are_left_to_python() -> None:
    class Mine(MarkdownIt):
        pass

    class Renderer(RendererHTML):
        def text(self, tokens: Any, idx: int, options: Any, env: Any) -> str:
            return "t"

    assert not is_fast(Mine())
    assert MarkdownIt(renderer_cls=Renderer).render("a") == "<p>t</p>\n"


@pytest.mark.parametrize(
    ("owner", "name", "value"),
    [
        (utils, "isStrSpace", lambda ch: ch == " "),
        (utils, "escapeHtml", str),
        (state_block, "len", lambda found: 0),
        (state_block.StateBlock, "isEmpty", lambda self, line: True),
        (Token, "attrSet", lambda self, name, value: None),
        (RendererHTML, "text", lambda self, *a: "t"),
    ],
)
def test_changed_library_is_left_to_python(monkeypatch: pytest.MonkeyPatch, owner: Any, name: str, value: Any) -> None:
    md = MarkdownIt()
    assert is_fast(md)
    monkeypatch.setattr(owner, name, value, raising=False)
    assert not is_fast(md)
    monkeypatch.undo()
    assert is_fast(md)


def test_a_changed_table_is_noticed(monkeypatch: pytest.MonkeyPatch) -> None:
    from oxiport_markdown_it.common.entities import entities

    html_block = importlib.import_module("oxiport_markdown_it.rules_block.html_block")

    monkeypatch.setitem(entities, "mine", "M")
    assert MarkdownIt().render("&mine;") == "<p>M</p>\n"
    monkeypatch.setattr(html_block, "HTML_SEQUENCES", html_block.HTML_SEQUENCES[:1])
    assert not is_fast(MarkdownIt())


def test_debug_logging_is_kept(caplog: pytest.LogCaptureFixture) -> None:
    with caplog.at_level(logging.DEBUG, logger="oxiport_markdown_it"):
        MarkdownIt().render("a")
    assert any("entering paragraph" in message for message in caplog.messages)


def test_linkify() -> None:
    pytest.importorskip("linkify_it")
    md = MarkdownIt("gfm-like")
    assert not is_fast(md)
    assert md.render("www.a.de") == '<p><a href="http://www.a.de">www.a.de</a></p>\n'


def test_errors_are_those_of_the_library() -> None:
    md = MarkdownIt()
    md.disable("paragraph")
    with pytest.raises(RuntimeError, match="none of the block rules matched"):
        md.render("a")
    with pytest.raises(TypeError, match="Input data should be a string"):
        md.render(b"a")


def test_nothing_new_on_the_instance() -> None:
    md = MarkdownIt()
    before = set(vars(md)), set(dir(md))
    md.render("a")
    assert (set(vars(md)), set(dir(md))) == before
    assert port.__version__ == "4.4.0"


def test_rust_stays_in_use_after_the_rest_of_the_library() -> None:
    for name in ("tree", "cli.parse", "presets", "server_render"):
        with contextlib.suppress(ImportError):
            importlib.import_module("oxiport_markdown_it." + name)
    tree = importlib.import_module("oxiport_markdown_it.tree")
    md = MarkdownIt()
    assert tree.SyntaxTreeNode(md.parse(TEXT)).pretty()
    changed = MarkdownIt()
    changed.add_render_rule("em_open", lambda self, *a: "<i>")
    changed.inline.ruler.push("mine", _rule)
    changed.inline.add_terminator_char("é")
    changed.render(TEXT)
    MarkdownIt("commonmark", {"highlight": lambda *a: ""}).render(TEXT)
    MarkdownIt("commonmark", {"maxNesting": 3}).render(TEXT)
    MarkdownIt(options_update={"linkify": False}).parseInline(TEXT)
    assert is_fast(MarkdownIt()) and is_fast(md)


def test_uses_of_a_reference_share_its_address_and_title() -> None:
    md = MarkdownIt()
    assert is_fast(md)
    text = "[a]: /address 'title'\n\n" + "[a] " * 5
    for env in ({}, {"references": {"A": {"href": "/address", "title": "title"}}}):
        links = [token for token in md.parse(text, env)[1].children if token.type == "link_open"]
        assert len(links) == 5
        for name, value in (("href", "/address"), ("title", "title")):
            assert {token.attrs[name] for token in links} == {value}
            assert len({id(token.attrs[name]) for token in links}) == 1


def look_at_types() -> None:
    """Read hints and docstrings as tools do, for which Python adds names to modules and classes."""
    for name, module in list(sys.modules.items()):
        if name.partition(".")[0] == "oxiport_markdown_it":
            for value in (module, *vars(module).values()):
                if value is module or isinstance(value, type):
                    with contextlib.suppress(Exception):
                        typing.get_type_hints(value)
                    getattr(value, "__doc__", None)


def slow_check(*arguments: object) -> bool:
    raise AssertionError("checked again")


def test_looking_at_types_is_no_change(monkeypatch):
    md = MarkdownIt()
    look_at_types()
    assert is_fast(md)
    monkeypatch.setattr(_guard, "_has_new_names", slow_check)
    monkeypatch.setattr(_guard, "is_same", slow_check)
    assert is_fast(md)
    monkeypatch.undo()
    monkeypatch.setattr(state_block, "len", lambda value: 0, raising=False)
    assert not is_fast(md)
