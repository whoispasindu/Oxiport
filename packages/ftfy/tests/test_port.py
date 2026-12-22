"""Checks of the port that need no original: paths into Rust, odd arguments and changes to the library."""

from __future__ import annotations

import _thread
import doctest
import re
import signal
import sys
import threading
import time
from pathlib import Path
from types import ModuleType

import pytest

import oxiport_ftfy as port
from oxiport_ftfy import ExplainedText, ExplanationStep, TextFixerConfig, _live, badness, chardata, fixes
from oxiport_ftfy.bad_codecs import sloppy, utf8_variants
from oxiport_ftfy.badness import is_bad

BROKEN = "sÃ³"
STEPS = [ExplanationStep("encode", "latin-1"), ExplanationStep("decode", "utf-8")]
MODULES = [port, badness, chardata, fixes, sloppy, utf8_variants]


@pytest.fixture
def answers(monkeypatch):
    """Notes for each call whether Rust gave the answer."""
    answers = []
    run = _live.run

    def spy(*arguments):
        result = run(*arguments)
        answers.append(result is not NotImplemented)
        return result

    monkeypatch.setitem(vars(_live), "run", spy)
    return answers


@pytest.mark.parametrize("module", MODULES, ids=lambda module: module.__name__)
def test_examples_in_the_documentation(module: ModuleType):
    names = {"ftfy": port, "ftfy.bad_codecs": port.bad_codecs}
    with pytest.MonkeyPatch.context() as patch:
        for name, value in names.items():
            patch.setitem(sys.modules, name, value)
        outdated_in_the_original = 1 if module is port else 0
        assert doctest.testmod(module, report=False).failed == outdated_in_the_original


@pytest.mark.parametrize(
    ("broken", "fixed"),
    [
        ("plain text", "plain text"),
        ("schÃ¶n", "schön"),
        ("âœ” No problems", "✔ No problems"),
        ("l’humanitÃ©", "l'humanité"),
        ("&lt;&eacute;&#x27;&#8364;&gt;", "<é'€>"),
        ("<p>&eacute;", "<p>&eacute;"),
        ("ＬＯＵＤ　ＮＯＩＳＥＳ ﾊﾝｶｸ", "LOUD NOISES ハンカク"),
        ("ﬂuﬃest \u201cquotes\u201d", 'fluffiest "quotes"'),
        ("a\r\nb\u2028c\rd", "a\nb\nc\nd"),
        ("\x1b[36;44mblue\x1b[0m\x07\ufeff", "blue"),
        ("e\u0301", "é"),
        ("&amp;amp;amp;", "&"),
    ],
)
def test_rust_fixes_ordinary_text(answers, broken: str, fixed: str):
    assert port.fix_text(broken) == fixed
    assert answers == [True]


@pytest.mark.parametrize(
    "options",
    [
        {name: False for name in TextFixerConfig._fields[:13]},
        {"unescape_html": True, "normalization": None, "max_decode_length": 3},
        {"normalization": "NFKD", "explain": False},
    ],
)
def test_rust_knows_the_options(answers, options):
    port.fix_text(BROKEN, **options)
    port.fix_text(BROKEN, TextFixerConfig(**options))
    port.fix_and_explain(BROKEN, **options)
    port.fix_encoding_and_explain(BROKEN, **options)
    port.fix_text_segment(BROKEN, **options)
    assert answers == [True] * 5


def test_results_are_named_tuples():
    result = port.fix_and_explain(BROKEN)
    assert result == ExplainedText("só", STEPS)
    assert type(result) is ExplainedText
    assert {type(step) for step in result.explanation} == {ExplanationStep}
    assert port.fix_and_explain(BROKEN, explain=False).explanation is None


@pytest.mark.parametrize("text", [b"bytes", None, 5, ["a"]])
def test_wrong_types(text):
    with pytest.raises((UnicodeError, TypeError, AttributeError)):
        port.fix_text(text)


class Text(str):
    pass


@pytest.mark.parametrize(
    ("text", "options", "fixed"),
    [
        (BROKEN + "\ud800", {}, "só\ufffd"),
        (Text(BROKEN), {}, "só"),
        (BROKEN, {"uncurl_quotes": 1}, "só"),
        (BROKEN, {"unescape_html": "no"}, "só"),
    ],
)
def test_unusual_text_and_options_are_left_to_python(answers, text, options, fixed):
    assert port.fix_text(text, **options) == fixed
    assert answers[0] is False


def test_wrong_options():
    with pytest.raises(ValueError, match="normalization"):
        port.fix_text(BROKEN, normalization="NFX")
    with pytest.raises((TypeError, ValueError), match="unexpected field names"):
        port.fix_text(BROKEN, bogus=True)
    with pytest.warns(DeprecationWarning, match="fix_entities"):
        port.fix_text(BROKEN, fix_entities=True)


@pytest.mark.parametrize(
    ("module", "name", "value", "expected"),
    [
        (port, "is_bad", lambda text: False, "sÃ³ fi"),
        (badness, "BADNESS_RE", re.compile("x"), "sÃ³ fi"),
        (fixes, "LIGATURES", {}, "só ﬁ"),
        (port, "FIXERS", port.FIXERS | {"fix_latin_ligatures": str.upper}, "SÓ FI"),
    ],
)
def test_replaced_parts_are_used(monkeypatch, module: ModuleType, name: str, value: object, expected: str):
    with monkeypatch.context() as patch:
        patch.setattr(module, name, value)
        assert port.fix_text("sÃ³ ﬁ") == expected
    assert not _live.is_changed()
    assert port.fix_text("sÃ³ ﬁ") == "só fi"


def test_changed_tables_are_used(monkeypatch):
    with monkeypatch.context() as patch:
        patch.setitem(chardata.HTML_ENTITIES, "&oxiport;", "ox")
        patch.setitem(chardata.LIGATURES, ord("ﬁ"), "FI")
        patch.setitem(chardata.CONTROL_CHARS, ord("x"), None)
        patch.setitem(port.FIXERS, "uncurl_quotes", str.upper)
        assert port.fix_text("&oxiport; xﬁ\u2019") == "OX XFI\u2019"
    assert port.fix_text("&oxiport; xﬁ\u2019") == "&oxiport; xfi'"


@pytest.mark.parametrize(
    ("table", "removed", "added", "text"),
    [
        (chardata.CONTROL_CHARS, 0x7F, {0xAD: None}, "a\xadb"),
        (chardata.LIGATURES, 0xFB06, {ord("-"): ""}, "a-b"),
        (chardata.WIDTH_MAP, 0x3000, {0x2003: ""}, "a\u2003b"),
    ],
)
def test_tables_of_the_same_size_are_used(table, removed, added, text):
    content = dict(table)
    del table[removed]
    table.update(added)
    assert port.fix_text(text) == "ab"
    table.clear()
    table.update(content)
    assert not _live.is_changed()


def test_changed_defaults_are_used(monkeypatch):
    new = port.TextFixerConfig.__new__
    with monkeypatch.context() as patch:
        patch.setattr(new, "__defaults__", (*new.__defaults__[:9], False, *new.__defaults__[10:]))
        assert port.fix_text("“sÃ³”") == "“só”"
    assert port.fix_text("“sÃ³”") == '"só"'


def test_replaced_html_unescape_is_used(monkeypatch):
    monkeypatch.setattr("html.unescape", lambda text: "?")
    assert port.fix_text("&#65;") == "?"


def test_signals_stop_long_work():
    def stop(*arguments):
        raise InterruptedError

    before = signal.signal(signal.SIGINT, stop)
    try:
        for text in ("&amp;" * 4_000_000, "Ã© Ā " * 4_000_000):
            timer = threading.Timer(0.1, _thread.interrupt_main)
            started = time.monotonic()
            timer.start()
            with pytest.raises(InterruptedError):
                port.fix_and_explain(text)
            assert time.monotonic() - started < 5
    finally:
        signal.signal(signal.SIGINT, before)


def test_new_names_change_nothing():
    port.my_own_name = 1
    assert not _live.is_changed()
    del port.my_own_name


@pytest.mark.parametrize("errors", ["strict", "replace", "ignore"])
def test_variants_of_utf_8(errors: str):
    data = b"\xed\xa0\xbd\xed\xb8\x8d \xc0\x80 " + "한국 é".encode()
    assert data.decode("utf-8-variants", errors) == "\U0001f60d \0 한국 é"
    assert bytearray(data).decode("utf-8-variants", errors) == "\U0001f60d \0 한국 é"


@pytest.mark.parametrize(
    "piece",
    [
        "&amp;" * 200,
        "&" + "a" * 30000,
        "\x1b[1" * 10000,
        "Ã" * 5000,
        "Ã Â " * 3000,
        "Ã¢â‚¬" * 3000,
        "â€" * 5000,
        "\r" * 30000,
    ],
    ids=range(8),
)
def test_hostile_text_is_quick(piece: str):
    port.fix_text(piece)
    is_bad(piece)


def test_deeply_garbled_text():
    text = "é"
    for _ in range(12):
        text = text.encode().decode("latin-1")
    assert port.fix_text(text) == "é"
    assert port.fix_text(f"日本 {text} 日本") == "日本 é 日本"


def test_upstream_example_file():
    example = Path(__file__).parent / "upstream" / "face.txt"
    assert port.fix_text(example.read_text(encoding="utf-8")) == "┒(⌣˛⌣)┎\n"
