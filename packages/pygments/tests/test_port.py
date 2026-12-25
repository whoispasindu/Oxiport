"""Tests for what the port adds to the original."""

from __future__ import annotations

import copy
import io
import pickle
import re
import subprocess
import sys
import threading
import time
from importlib.metadata import version
from typing import Any

import pytest

import oxiport_pygments as pygments
import oxiport_pygments.lexer
import oxiport_pygments.lexers
from oxiport_pygments import _core, _fast
from oxiport_pygments.formatters import HtmlFormatter, TerminalFormatter
from oxiport_pygments.lexer import (
    ExtendedRegexLexer,
    LexerContext,
    RegexLexer,
    bygroups,
    this,
    using,
)
from oxiport_pygments.lexers import JsonLexer, PythonLexer, YamlLexer, get_all_lexers, get_lexer_by_name
from oxiport_pygments.token import Name, Number, Text, Token, Whitespace

CODE = "def f(x):\n    return 'a' + str(x)  # done\n"


def run_python(script: str, *options: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, *options, "-c", script], capture_output=True, text=True, timeout=60)


def test_versions() -> None:
    assert pygments.__version__ == "2.21.1"
    assert pygments.__oxiport_version__ == version("oxiport-pygments")


def test_never_imports_the_original() -> None:
    script = """
import sys, oxiport_pygments
from oxiport_pygments import formatters, lexers, styles
oxiport_pygments.highlight("a = 1", lexers.PythonLexer(), formatters.HtmlFormatter(style="monokai"))
[styles.get_style_by_name(name) for name in styles.get_all_styles()]
[lexers.get_lexer_by_name(aliases[0]) for _, aliases, _, _ in lexers.get_all_lexers() if aliases]
assert not [name for name in sys.modules if name.partition(".")[0] == "pygments"]
"""
    result = run_python(script)
    assert result.returncode == 0, result.stderr


def test_command() -> None:
    command = [sys.executable, "-m", "oxiport_pygments", "-l", "python", "-f", "html"]
    result = subprocess.run(command, input="a = 1", capture_output=True, text=True, check=True)
    assert '<span class="mi">1</span>' in result.stdout


@pytest.mark.parametrize("lexer", [PythonLexer(), JsonLexer(), YamlLexer()])
def test_tokens_come_from_rust(lexer: Any) -> None:
    assert type(_fast.source(lexer.get_tokens("a: 1\n"))) is _core.Tokens


@pytest.mark.parametrize("name", ["PythonLexer", "RubyLexer", "YamlLexer", "MarkdownLexer", "BashSessionLexer"])
def test_nothing_falls_back_to_the_original_loops(monkeypatch: pytest.MonkeyPatch, name: str) -> None:
    def fail(*arguments: object) -> None:
        raise AssertionError("the original loop runs")

    monkeypatch.setattr(oxiport_pygments.lexer, "_python_tokens", fail)
    monkeypatch.setattr(oxiport_pygments.lexer, "_python_context_tokens", fail)
    text = "x = \"a#{b}\"\n/a#{c}/ =~ d\n# e\n$ f 'g'\n- h: [1, 2]\n"
    assert list(getattr(pygments.lexers, name)().get_tokens(text))


SUBINTERPRETER = """
import sys
try:
    import _interpreters as interpreters
except ImportError:
    import _xxsubinterpreters as interpreters

code = '''if True:
    from oxiport_pygments import highlight, lexers, formatters
    texts = {"python": "a = [1] $", "json": "[1]", "yaml": "a: 1", "ruby": "/a/", "pycon": ">>> 1"}
    for name, text in texts.items():
        for make in (formatters.HtmlFormatter, formatters.TerminalFormatter, formatters.Terminal256Formatter):
            print(repr(highlight(text, lexers.get_lexer_by_name(name), make())), flush=True)
'''
STEPS
"""
CREATE = {
    "isolated": "interpreters.run_string(interpreters.create(), code)",
    "shared": """
try:
    other = interpreters.create("legacy")
except TypeError:
    other = interpreters.create(isolated=False) if sys.version_info >= (3, 10) else interpreters.create()
interpreters.run_string(other, code)
""",
}


@pytest.mark.parametrize("kind", CREATE)
@pytest.mark.parametrize("is_first", [True, False])
def test_subinterpreters(kind: str, is_first: bool) -> None:
    here, inside = "exec(code)", CREATE[kind]
    steps = [inside, here, inside] if is_first else [here, inside, here]
    result = run_python(SUBINTERPRETER.replace("STEPS", "\nprint('---', flush=True)\n".join(steps)))
    first, second, third = result.stdout.split("---")
    assert first.strip(), result.stderr
    assert first.strip() == second.strip() == third.strip(), result.stderr


def test_nearly_every_lexer_uses_rust() -> None:
    lexers = [get_lexer_by_name(aliases[0]) for _, aliases, _, _ in get_all_lexers() if aliases]
    regex_lexers = [lexer for lexer in lexers if isinstance(lexer, RegexLexer)]
    rules = [rule for lexer in regex_lexers for state in lexer._tokens.values() for rule, _, _ in state]
    assert len(regex_lexers) > 450
    assert sum(rule.parsed for rule in rules) > 0.999 * len(rules)


def test_rule_is_like_a_match_method() -> None:
    rule = _core.Rule(r"(\w)b", re.IGNORECASE)
    assert rule("xAB", 1).span() == (1, 3)
    assert rule("abab", 2, 3) is None
    assert rule.__self__ is re.compile(r"(\w)b", re.IGNORECASE)
    assert pickle.loads(pickle.dumps(rule)).pattern == rule.pattern
    with pytest.raises(re.error, match="missing \\), unterminated subpattern at position 0"):
        _core.Rule("(", 0)


@pytest.mark.parametrize("remake", [copy.copy, copy.deepcopy, lambda lexer: pickle.loads(pickle.dumps(lexer))])
def test_copies_of_lexers(remake: Any) -> None:
    lexer = PythonLexer(stripall=True)
    list(lexer.get_tokens(CODE))
    assert list(remake(lexer).get_tokens(CODE)) == list(lexer.get_tokens(CODE))


def test_changed_rules_are_noticed() -> None:
    class Words(RegexLexer):
        tokens = {"root": [(r"\w+", Name), (r"\s+", Text)]}

    assert [kind for kind, _ in Words().get_tokens("a 1")] == [Name, Text, Name, Text]
    number = re.compile(r"\d+").match, Number, None
    Words._tokens["root"].insert(0, number)
    assert [kind for kind, _ in Words().get_tokens("a 1")] == [Name, Text, Number, Text]
    Words._tokens["root"] = [number]
    assert [kind for kind, _ in Words().get_tokens("a 1")] == [Token.Error, Token.Error, Number, Whitespace]


def test_replaced_methods_are_used() -> None:
    class Shouting(PythonLexer):
        def get_tokens_unprocessed(self, text: str, stack: Any = ("root",)) -> Any:
            for at, kind, value in super().get_tokens_unprocessed(text, stack):
                yield at, kind, value.upper()

    assert "".join(value for _, value in Shouting().get_tokens(CODE)) == CODE.upper()

    class Loud(HtmlFormatter):
        def format_unencoded(self, tokensource: Any, outfile: Any) -> None:
            super().format_unencoded(((kind, value.upper()) for kind, value in tokensource), outfile)

    assert "RETURN" in pygments.highlight(CODE, PythonLexer(), Loud())


def test_closing_and_reading_on() -> None:
    tokens = PythonLexer().get_tokens_unprocessed(CODE)
    assert next(tokens) == (0, Token.Keyword, "def")
    tokens.close()
    assert list(tokens) == []


def test_error_in_a_function() -> None:
    def broken(lexer: Any, match: Any) -> Any:
        yield match.start(), Name, match.group()
        raise ValueError("no")

    class Broken(RegexLexer):
        tokens = {"root": [(r"a", broken), (r"b", Name)]}

    tokens = Broken().get_tokens_unprocessed("bab")
    assert [next(tokens), next(tokens)] == [(0, Name, "b"), (1, Name, "a")]
    with pytest.raises(ValueError, match="no"):
        next(tokens)
    assert list(tokens) == []


@pytest.mark.parametrize("base", [RegexLexer, ExtendedRegexLexer])
def test_lexers_inside_themselves(base: Any) -> None:
    def again(lexer: Any, match: Any, context: Any = None) -> Any:
        yield from lexer.get_tokens_unprocessed(match.group())

    errors = []

    def lex(action: Any) -> None:
        lexer = type("Endless", (base,), {"tokens": {"root": [(r".+", action)]}})()
        try:
            list(lexer.get_tokens("abc"))
        except RecursionError as error:
            errors.append(error)

    for action in (again, using(this)):
        thread = threading.Thread(target=lex, args=(action,))
        thread.start()
        thread.join()
    assert len(errors) == 2


@pytest.mark.parametrize("base", ["RegexLexer", "ExtendedRegexLexer"])
def test_lexers_inside_themselves_need_little_stack(base: str) -> None:
    """The recursion limit is low, because 1000 calls in Python can overflow a small stack without the port."""
    script = (
        "import sys, threading\n"
        "from oxiport_pygments.lexer import ExtendedRegexLexer, RegexLexer\n"
        "def again(lexer, match, context=None):\n"
        "    yield from lexer.get_tokens_unprocessed(match.group())\n"
        f"class Endless({base}):\n"
        "    tokens = {'root': [(r'.+', again)]}\n"
        "def lex():\n"
        "    try:\n"
        "        list(Endless().get_tokens('abc'))\n"
        "    except RecursionError:\n"
        "        print('stopped')\n"
        "Endless()\n"
        "threading.stack_size(256 * 1024)\n"
        "thread = threading.Thread(target=lex)\n"
        "sys.setrecursionlimit(100)\n"
        "thread.start()\n"
        "thread.join()\n"
    )
    assert run_python(script).stdout == "stopped\n"


def test_embedded_lexer_in_a_context() -> None:
    class Inner(RegexLexer):
        tokens = {"root": [(r"[a-z]", Name)]}

    class Outer(ExtendedRegexLexer):
        tokens = {"root": [(r"<[^>]*>", using(Inner)), (r"\d", Number)]}

    context = LexerContext("1<\n>\n", 0)
    tokens = list(Outer().get_tokens_unprocessed(context=context))
    assert [kind for _, kind, _ in tokens] == [Number, Token.Error, Whitespace, Token.Error, Text]
    assert (context.pos, context.stack) == (5, ["root"])


def test_reads_ahead_without_getting_stuck() -> None:
    class Circles(RegexLexer):
        tokens = {"root": [(r"a", Name), (r"(?=b)", bygroups())]}

    assert next(Circles().get_tokens_unprocessed("ab")) == (0, Name, "a")


def test_interrupt_in_a_circle() -> None:
    script = (
        "import _thread, threading\n"
        "from oxiport_pygments.lexer import RegexLexer, default\n"
        "class Circles(RegexLexer):\n"
        "    tokens = {'root': [default('#push'), default('#pop')], 'x': []}\n"
        "class Turns(RegexLexer):\n"
        "    tokens = {'root': [default('x')], 'x': [default('#pop')]}\n"
        "threading.Timer(0.5, _thread.interrupt_main).start()\n"
        "try:\n"
        "    list(Turns().get_tokens('a'))\n"
        "except KeyboardInterrupt:\n"
        "    print('stopped')\n"
    )
    assert run_python(script).stdout == "stopped\n"


def test_patterns_that_take_long_go_to_python() -> None:
    class Slow(RegexLexer):
        tokens = {"root": [(r"(?:a|a)*b", Name), (r"a+", Text)]}

    assert list(Slow().get_tokens_unprocessed("a" * 18)) == [(0, Text, "a" * 18)]


def test_threads() -> None:
    lexer, expected = PythonLexer(), pygments.highlight(CODE * 200, PythonLexer(), HtmlFormatter())
    results: list[str] = []

    def work() -> None:
        for _ in range(5):
            results.append(pygments.highlight(CODE * 200, lexer, HtmlFormatter()))

    threads = [threading.Thread(target=work) for _ in range(8)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert results == [expected] * 40


def test_odd_text() -> None:
    for text in ("", "\ud800", "a\x00b", "é" * 1000 + "𝒳", "\ufeffx", "\r\n\r"):
        tokens = list(PythonLexer().get_tokens(text, unfiltered=True))
        assert "".join(value for _, value in tokens).strip() == text.replace("\r", "\n").strip("\ufeff\n")


def test_positions_count_characters() -> None:
    text = "é = 'ß𝒳'; b = 1\n"
    for at, _, value in PythonLexer().get_tokens_unprocessed(text):
        assert text[at : at + len(value)] == value


def test_terminal_output_to_any_file() -> None:
    class Writer(io.StringIO):
        def write(self, text: str) -> int:
            return super().write(text.replace("\x1b", "^"))

    writer = Writer()
    pygments.highlight("a = 1", PythonLexer(), TerminalFormatter(), writer)
    assert "^[" in writer.getvalue() and "\x1b" not in writer.getvalue()


@pytest.mark.parametrize(
    ("name", "text"),
    [
        ("SlimLexer", "a\n" * 20000),
        ("RubyLexer", '"#{' * 10000 + "<<A\nA\n" * 10000),
        ("EvoqueLexer", "\u00e9" + "$begin{a}" * 40000),
        ("PostgresLexer", "$\u00e9$x$\u00e9$ " * 20000),
        ("OrgLexer", "#+BEGIN_SRC\n" * 20000),
        ("CSharpLexer", "a b\n" * 20000),
        ("ChapelLexer", '"' + "\\" * 20000),
        ("TurtleLexer", "a" * 20000),
    ],
    ids=["slim", "ruby", "evoque", "postgres", "org", "csharp", "chapel", "turtle"],
)
def test_time_grows_with_the_length_only(name: str, text: str) -> None:
    lexer = getattr(pygments.lexers, name)()
    start = time.perf_counter()
    assert "".join(value for _, _, value in lexer.get_tokens_unprocessed(text)) == text
    assert time.perf_counter() - start < 5


def test_an_error_is_not_kept_as_an_answer(monkeypatch: pytest.MonkeyPatch) -> None:
    class Lexer(RegexLexer):
        tokens = {"root": [("[\u0436-\u0438]", Name), (".", Text)]}  # noqa: RUF012

    def fail(*arguments: object) -> None:
        raise KeyboardInterrupt

    lexer = Lexer()
    list(lexer.get_tokens_unprocessed("a"))
    with monkeypatch.context() as patch:
        patch.setattr(re, "compile", fail)
        with pytest.raises(KeyboardInterrupt):
            list(lexer.get_tokens_unprocessed("\u0436"))
    assert list(lexer.get_tokens_unprocessed("\u0436")) == [(0, Name, "\u0436")]
