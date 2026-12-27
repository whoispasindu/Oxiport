"""The rules of the port and the bugs found while writing it, compared with the original."""

from __future__ import annotations

import contextlib
import importlib
import inspect
import re
import sys
import typing
from importlib.metadata import version
from typing import Any

import pytest

import oxiport_jsbeautifier as port

CASES = [
    ("{\r\n a()\r\n}", {}),
    ("\t  a = {b: 1, c: [2, 3]};", {}),
    ("<= let </a>", {"e4x": True, "brace_style": "end-expand", "wrap_line_length": 10}),
    ("x = <a>", {"e4x": True}),
    ("x = <a b={c {d} e}>t</a>; y = <{f}>u</{f}>;", {"e4x": True}),
    ("x = <![CDATA[ a ]]> + <a x={} />", {"e4x": True}),
    ("x = </a ", {"e4x": True}),
    ("a = 1", {"templating": "smarty"}),
    ("a = {{ b }} <% c %> <?php d ?> {# e #}", {"templating": "django,erb,handlebars,php"}),
    ("a = '\\x41\\u0042\\u{43}\\x22 \\x00 \\u{110000}'", {"unescape_strings": True}),
    ("a = '\\ud800'", {"unescape_strings": True}),
    ("a = '\\x41\\x80'", {"unescape_strings": True}),
    ("a = `b${`c${d}`}e`", {}),
    ("a = " + "`${" * 2000, {}),
    ("/* beautify ignore:start */\n  a  =  1\n/* beautify ignore:end */\nb=2", {}),
    ("/* beautify preserve:start */\n  a  =  1\n/* beautify preserve:end */\nb=2", {}),
    ("/**\n* a\n*/\nfunction b() {\n    /*\n     c\n     */\n}", {}),
    ("#!/usr/bin/node  \nvar a = #1=[#1#]", {}),
    ("<!-- a\nb()\n--> c", {}),
    ("a = \u0663.\u0661 + \uff11; \u00e9t\u00e9 = '\U0001f600\x00'", {}),
    ("a\u2028b\u2029c\x85d\x1ce\u180ef\ufeffg", {}),
    ("if (a) b(); else if (c) d(); else { e() }", {"brace_style": "expand", "jslint_happy": True}),
    ("var a = 1, b = 2, c = function() { return [a, b] }", {"comma_first": True, "keep_array_indentation": True}),
    ("aaaa && bbbb || cccc ? dddd : eeee + ffff", {"wrap_line_length": 8, "operator_position": "after-newline"}),
    ("a.b().c().d()", {"break_chained_methods": True, "unindent_chained_methods": True}),
    ("a  b", {"indent_size": 0, "indent_level": 3, "indent_empty_lines": True}),
    ("{a;\n\n\nb}", {"indent_size": 65}),
    ("{a}", {"indent_char": "\udcff"}),
    ("a\nb", {"eol": "\udcff"}),
    ("a = '\udc80'", {}),
    ("", {"end_with_newline": True}),
    ("  a", {"disabled": True}),
]


def outcome(function: Any) -> Any:
    try:
        return function()
    except Exception as error:
        return type(error).__name__, str(error) if not isinstance(error, RecursionError) else ""


def beautify(library: Any, source: Any, values: dict[str, Any]) -> Any:
    def run() -> Any:
        options = library.default_options()
        for name, value in values.items():
            setattr(options, name, value)
        return library.beautify(source, options)

    return outcome(run)


@pytest.mark.parametrize(("source", "values"), CASES, ids=range(len(CASES)))
def test_case(original: Any, source: str, values: dict[str, Any]):
    assert beautify(port, source, values) == beautify(original, source, values)


@pytest.mark.parametrize("source", [None, b"a", 3, ["a"]])
def test_other_sources(original: Any, source: Any):
    assert outcome(lambda: port.beautify(source)) == outcome(lambda: original.beautify(source))


def test_list_with_a_wrong_length(original: Any):
    class Long(list):
        def __len__(self) -> int:
            return 2**62

    names = {"templating": Long(["django"])}
    assert beautify(port, "a = '{{  b  }}'", names) == beautify(original, "a = '{{  b  }}'", names)


def test_no_options_is_not_the_line_break_of_the_text(original: Any):
    assert port.beautify("a\r\nb", None) == original.beautify("a\r\nb", None) == "a\nb"
    assert port.beautify("a\r\nb") == original.beautify("a\r\nb") == "a\r\nb"


def test_signatures(original: Any):
    for name in port.__all__:
        ours, theirs = (str(inspect.signature(getattr(each, name))) for each in (port, original))
        assert re.sub(r"0x\w+|oxiport_|\S+TextIOWrapper[^>]*>", "", ours) == re.sub(
            r"0x\w+|\S+TextIOWrapper[^>]*>", "", theirs
        )


def test_version():
    assert port.__version__ == "2.0.3"
    assert port.__oxiport_version__ == version("oxiport-jsbeautifier")


def test_rust_does_ordinary_calls(monkeypatch: pytest.MonkeyPatch):
    def fail(*arguments: Any, **options: Any) -> None:
        raise AssertionError("ran in Python")

    core = port._fast._core
    results = []

    class Core:
        @staticmethod
        def beautify(*arguments: Any) -> Any:
            results.append(core.beautify(*arguments))
            return results[-1]

    monkeypatch.setattr(port._fast, "_core", Core)
    assert port.beautify("a(  )") == "a()"
    assert results == ["a()"]


def sub(name: str) -> Any:
    return importlib.import_module(f"{port.__name__}.{name}")


def test_replaced_method(monkeypatch: pytest.MonkeyPatch):
    cls = sub("javascript.beautifier").Beautifier
    monkeypatch.setattr(cls, "handle_comma", lambda self, token: self.print_token(token, ";"))
    assert port.beautify("f(a,b)") == "f(a;b)"


def test_new_name_that_hides_a_built_in(monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(sub("javascript.beautifier"), "range", lambda *numbers: [], raising=False)
    assert port.beautify("a();\n\n\nb();") == "a();\nb();"


def test_replaced_class(monkeypatch: pytest.MonkeyPatch):
    class Own(port.Beautifier):
        def unpack(self, source: str, evalcode: bool = False) -> str:
            return source + ";z"

    monkeypatch.setattr(port, "Beautifier", Own)
    assert port.beautify("a") == "a;\nz"


def test_replaced_pattern_and_set(monkeypatch: pytest.MonkeyPatch):
    tokenizer = sub("javascript.tokenizer")
    monkeypatch.setattr(tokenizer, "reserved_word_pattern", re.compile("^(?:x)$"))
    assert not port._guard.is_unchanged()
    monkeypatch.undo()
    positions = sub("javascript.beautifier").OPERATOR_POSITION_BEFORE_OR_PRESERVE
    positions.append("x")
    try:
        assert not port._guard.is_unchanged()
    finally:
        positions.pop()
    assert port._guard.is_unchanged()


def test_state_of_a_beautifier(original: Any):
    states = []
    for library in (original, port):
        beautifier = library.Beautifier()
        code = beautifier.beautify("a = {\r\n}")
        output = beautifier._output
        states.append((code, sorted(vars(beautifier)), beautifier._options.eol, output.get_line_number()))
    assert states[0] == states[1]


def test_near_the_recursion_limit():
    def dive(depth: int) -> str:
        return dive(depth - 1) if depth else port.beautify("a(`${b}`)")

    assert dive(sys.getrecursionlimit() - 100 - len(inspect.stack())) == "a(`${b}`)"


@pytest.mark.parametrize("piece", ["a = 1\n", "a(b, [c]);", "<a ", "x = {", "/* c */", "'s' + "])
def test_long_text(original: Any, piece: str):
    source = piece * 1500
    assert beautify(port, source, {"e4x": True}) == beautify(original, source, {"e4x": True})


def test_command_options_reach_rust(original: Any, tmp_path: Any, capsys: pytest.CaptureFixture[str]):
    results = []
    for library in (original, port):
        path = tmp_path / f"{library.__name__}.js"
        path.write_text("if(a){b}", encoding="utf-8")
        library.cli.write_beautified_output(library.beautify_file(str(path)), library.default_options(), str(path))
        results.append(path.read_text(encoding="utf-8"))
    assert results[0] == results[1]


def look_at_types() -> None:
    """Read hints and docstrings as tools do, for which Python adds names to modules and classes."""
    for name, module in list(sys.modules.items()):
        if name.partition(".")[0] == "oxiport_jsbeautifier":
            for value in (module, *vars(module).values()):
                if value is module or isinstance(value, type):
                    with contextlib.suppress(Exception):
                        typing.get_type_hints(value)
                    getattr(value, "__doc__", None)


def slow_check(*arguments: object) -> bool:
    raise AssertionError("checked again")


def test_looking_at_types_is_no_change(monkeypatch):
    look_at_types()
    assert port._guard.is_unchanged()
    monkeypatch.setattr(port._guard, "_has_new_names", slow_check)
    monkeypatch.setattr(port._guard, "_is_same", slow_check)
    assert port._guard.is_unchanged()
    monkeypatch.undo()
    monkeypatch.setattr(sub("javascript.beautifier"), "len", lambda value: 0, raising=False)
    assert not port._guard.is_unchanged()
