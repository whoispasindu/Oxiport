"""Compares the port with the original on sample files, damaged text, random lexers and random patterns."""

from __future__ import annotations

import contextlib
import io
import itertools
import random
import re
import warnings
from collections.abc import Callable
from pathlib import Path
from typing import Any

import pytest

import oxiport_pygments as port
import oxiport_pygments.formatters
import oxiport_pygments.lexer
import oxiport_pygments.lexers  # noqa: F401
from oxiport_pygments._core import Rule

original = pytest.importorskip("pygments")
pytest.importorskip("pygments.formatters")
pytest.importorskip("pygments.lexers")

SAMPLES = sorted((Path(__file__).parent / "upstream" / "snippets").glob("*/*.txt"))
FORMATTERS: list[tuple[str, dict[str, Any]]] = [
    ("HtmlFormatter", {}),
    ("HtmlFormatter", {"linenos": True, "full": True}),
    ("HtmlFormatter", {"noclasses": True, "linenos": "inline", "style": "monokai"}),
    ("HtmlFormatter", {"nowrap": True, "classprefix": "x&", "debug_token_types": True}),
    ("HtmlFormatter", {"hl_lines": [1, 3], "lineanchors": "l", "linespans": "s", "wrapcode": True}),
    ("HtmlFormatter", {"encoding": "utf-8", "lineseparator": "<br>"}),
    ("TerminalFormatter", {}),
    ("TerminalFormatter", {"bg": "dark", "linenos": True}),
    ("Terminal256Formatter", {"style": "monokai"}),
    ("TerminalTrueColorFormatter", {"style": "dracula"}),
    ("LatexFormatter", {}),
    ("RawTokenFormatter", {}),
]
ODD_TEXT = [
    "\n",
    "\r\n",
    "é",
    "\u2028",
    "\x85",
    "\x0c",
    '"',
    "'",
    "\\",
    "<",
    "&",
    "(",
    "}",
    "\x00",
    "ß",
    "𝒳",
    " ",
    "#",
    "/*",
]


def outcome(call: Callable[[], Any]) -> Any:
    try:
        return call()
    except Exception as error:
        return type(error).__name__, str(error).replace("oxiport_", "")


def read_sample(path: Path) -> str:
    text = path.read_text("utf-8").partition("\n---tokens---\n")[0]
    return text.rpartition("---input---\n")[2]


def damage(rng: random.Random, text: str) -> str:
    for _ in range(rng.choice([0, 1, 3, 10])):
        at = rng.randrange(len(text) + 1)
        text = text[:at] + rng.choice(ODD_TEXT) + text[at + rng.randrange(4) :]
    return text


def tokens_of(lexer: Any, text: str, **options: Any) -> list[Any]:
    return [(at, tuple(kind), value) for at, kind, value in lexer.get_tokens_unprocessed(text, **options)]


@pytest.mark.parametrize("part", range(20))
def test_same_highlighting(part: int) -> None:
    rng = random.Random(part)
    for path in SAMPLES[part::20]:
        text = damage(rng, read_sample(path))
        name, options = rng.choice(FORMATTERS)

        def run(module: Any, text: str = text, path: Path = path, name: str = name, options: Any = options) -> Any:
            lexer = module.lexers.get_lexer_by_name(path.parent.name)
            formatter = getattr(module.formatters, name)(**options)
            return tokens_of(lexer, text), module.highlight(text, lexer, formatter)

        assert outcome(lambda: run(port)) == outcome(lambda: run(original)), (path, text)


PIECES = [
    *(
        r"\w+",
        r"\s+",
        r"[a-c]+",
        r"(\w)(\s*)(\d?)",
        r"(a)?(b)?",
        r".",
        r"\n",
        r"^b",
        r"a$",
        r"\b\d",
        r"(?i)AB",
        r"[^\n]",
    ),
    *(
        r"x(?=y)",
        r"(?<!a)b",
        r"",
        r"\d*",
        r"(.)(?:\1)",
        r"é|ß",
        r"[\W_]",
        r"(?:a|ab)(c|bcd)(d*)",
        r"\Z",
        r".*?;",
        r"(a)(\w*)",
    ),
]
WORDS = [
    "a",
    "b",
    "ab",
    "abcd",
    "cc",
    "x",
    "xy",
    " ",
    "  ",
    "\n",
    "\n\n",
    "1",
    "42",
    ";",
    "é",
    "ß",
    "_",
    "AB",
    "\t",
    "?",
    "𝒳",
]
STATES = ["root", "one", "two"]


def random_lexer(module: Any, seed: int) -> Any:
    """A lexer with random rules. The same seed gives the same one for both libraries."""
    rng = random.Random(seed)
    tools, token = module.lexer, module.token.Token
    is_extended = rng.random() < 0.3
    base = tools.ExtendedRegexLexer if is_extended else tools.RegexLexer

    def two_tokens(lexer: Any, match: Any, context: Any = None) -> Any:
        yield match.start(), token.First, match.group()[:1]
        yield match.start() + 1, token.Rest, match.group()[1:]
        if context is not None:
            context.pos = match.end()

    def change_state(lexer: Any, match: Any, context: Any = None) -> Any:
        yield match.start(), token.Change, match.group()
        if context is not None:
            context.pos = min(match.end() + 1, context.end)
            context.stack.append("one")

    def action(pattern: str) -> Any:
        groups = re.compile(pattern).groups
        kinds = [token.Name, token.Text, token.Error, token.Number, two_tokens]
        if rng.random() < 0.5 or not groups:
            nested = [tools.using(tools.this), tools.using(tools.this, state="two"), tools.using(Inner), change_state]
            return rng.choice([*kinds, *nested])
        return tools.bygroups(*(rng.choice([*kinds, None, tools.using(Inner)]) for _ in range(groups)))

    def target() -> Any:
        moves: list[Any] = ["#pop", "#push", "one", "two", "#pop:2", ("one", "two"), ("#pop", "two"), ("#push", "#pop")]
        return rng.choice([*moves, tools.combined("one", "two")])

    def rule(state: str) -> Any:
        kind = rng.random()
        if kind < 0.06:
            return tools.default(target())
        if kind < 0.12:
            return tools.include("shared")
        if kind < 0.2:
            return tools.words(("a", "ab", "xy", "é"), suffix=rng.choice(["", r"\b"])), token.Word
        pattern = rng.choice(PIECES)
        return (pattern, action(pattern), target()) if rng.random() < 0.4 else (pattern, action(pattern))

    class Inner(tools.RegexLexer):
        tokens = {"root": [(r"[a-z]", token.Inner), (r"\d+", token.Inner.Number)]}

    rules = {name: [rule(name) for _ in range(rng.randint(1, 5))] for name in STATES}
    rules["shared"] = [(rng.choice(PIECES[:3]), token.Shared)]
    flags = rng.choice([re.MULTILINE, 0, re.IGNORECASE, re.DOTALL | re.MULTILINE])
    return type("Random", (base,), {"tokens": rules, "flags": flags}), is_extended


class EndlessError(BaseException):
    """Raised for rules that go around in circles, which they do in both libraries."""


def count_steps(lexer: Any) -> None:
    """Make a lexer of the original give up after many steps."""
    steps = iter(range(20_000))

    def counted(match: Any) -> Any:
        def step(*arguments: Any) -> Any:
            if next(steps, None) is None:
                raise EndlessError
            return match(*arguments)

        return step

    for state, rules in lexer()._tokens.items():
        lexer._tokens[state] = [(counted(match), action, target) for match, action, target in rules]


def some_tokens(module: Any, seed: int, text: str) -> Any:
    """The first tokens of a random lexer, and how it ends."""
    lexer, is_extended = random_lexer(module, seed)
    contexts: list[Any] = [None]
    if is_extended:
        end = max(len(text) - 1, 0)
        contexts.append(module.lexer.LexerContext(text, min(1, end), ["root", "two"], end))
    found: list[Any] = []
    if module is original:
        count_steps(lexer)
    for context in contexts:
        options = {"text": text} if context is None else {"context": context}
        try:
            for at, kind, value in itertools.islice(lexer().get_tokens_unprocessed(**options), 300):
                found.append((at, tuple(kind), value))
        except RecursionError:
            return found[:50], "RecursionError"
        except Exception as error:
            found.append((type(error).__name__, str(error).replace("oxiport_", "")))
        else:
            if context is not None and len(found) < 300:
                found.append((context.pos, context.stack, context.end))
    return found


@pytest.mark.parametrize("part", range(10))
def test_same_random_lexers(part: int) -> None:
    for seed in range(part * 1000, part * 1000 + 60):
        rng = random.Random(seed)
        text = "".join(rng.choice(WORDS) for _ in range(rng.choice([0, 3, 12, 60])))
        with contextlib.suppress(EndlessError):
            expected = some_tokens(original, seed, text)
            assert some_tokens(port, seed, text) == expected, (seed, text)


BITS = [
    *("(", "(?:", "(?=", "(?!", "(?<=", "(?<!", "(?P<n>", "(?P=n)", "(?i)", "(?s:", "(?x)", "(?#", ")", "[", "[^", "]"),
    *("{2}", "{,}", "{1,3}", "*", "+", "?", "*?", "??", "|", "\\", "\\1", "\\0", "\\012", "\\b", "\\Z", "\\d", "\\W"),
    *("\\x41", "\\q", "-", "^", "$", ".", "a", "é", "K", "#", " ", "\n", "&&", "[["),
]


def real_patterns() -> list[tuple[str, int]]:
    names = ["python", "javascript", "rust", "bash", "css", "sql", "perl", "ruby", "haskell", "latex", "ini", "yaml"]
    lexers = [port.lexers.get_lexer_by_name(name) for name in names]
    rules = [rule for lexer in lexers for state in lexer._tokens.values() for rule, _, _ in state]
    return sorted({(rule.pattern, rule.flags) for rule in rules if len(rule.pattern) < 100})


def compiled(make: Callable[[str, int], Any], pattern: str, flags: int) -> tuple[Any, Any, list[str]]:
    re.purge()
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        try:
            result, error = make(pattern, flags), None
        except Exception as raised:
            result, error = None, (type(raised), str(raised))
    return result, error, [str(warning.message) for warning in caught]


@pytest.mark.parametrize("seed", range(10))
def test_same_patterns(seed: int) -> None:
    rng = random.Random(seed)
    patterns = real_patterns()
    for _ in range(300):
        pattern, flags = rng.choice(patterns)
        for _ in range(rng.choice([0, 1, 1, 3])):
            at = rng.randrange(len(pattern) + 1)
            pattern = pattern[:at] + rng.choice(BITS) + pattern[at + rng.randrange(2) :]
        expected, *problems = compiled(re.compile, pattern, flags)
        rule, *port_problems = compiled(Rule, pattern, flags)
        assert port_problems == problems, (pattern, flags)
        if expected is None or not rule.parsed:
            continue
        for _ in range(4):
            text = "".join(rng.choice([*re.findall(r"\w+|\W", pattern), *BITS[-14:], ""]) for _ in range(5))
            match = expected.match(text)
            spans = None if match is None else list(match.regs)
            if spans is None or all(start <= end for start, end in spans):
                assert outcome(lambda rule=rule, text=text: rule.spans(text, 0)) in (
                    spans,
                    ("NotImplementedError", ""),
                ), (pattern, flags, text)


def odd_tokens(module: Any, rng: random.Random) -> list[Any]:
    names = ["Name", "Name.Function", "Comment", "Keyword.Type", "Foo.Bar", "Generic.Heading", "Operator"]
    tokens: list[Any] = []
    for _ in range(rng.randrange(14)):
        kind = module.token.string_to_tokentype(rng.choice(names))
        value: Any = "".join(rng.choice([*ODD_TEXT, "word"]) for _ in range(rng.randrange(4)))
        tokens.append(rng.choice([(kind, value)] * 30 + [[kind, value], (kind, value, 1), (kind, 5), None]))
    return tokens


@pytest.mark.parametrize("name, options", FORMATTERS)
def test_same_formatting(name: str, options: dict[str, Any]) -> None:
    def run(module: Any, seed: int) -> Any:
        rng = random.Random(seed)
        formatter = getattr(module.formatters, name)(**options)
        out: Any = io.BytesIO() if "encoding" in options or name == "RawTokenFormatter" else io.StringIO()
        errors = [outcome(lambda: module.format(odd_tokens(module, rng), formatter, out)) for _ in range(2)]
        return errors, out.getvalue()

    for seed in range(150):
        assert run(port, seed) == run(original, seed)
