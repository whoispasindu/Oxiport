"""Compares the port with the original when people change or extend parts of it."""

from __future__ import annotations

import copy
import functools
import gc
import inspect
import io
import itertools
import weakref
from collections.abc import Callable
from typing import Any
from unittest import mock

import pytest

import oxiport_pygments as port
import oxiport_pygments.formatters
import oxiport_pygments.lexer
import oxiport_pygments.lexers  # noqa: F401

original = pytest.importorskip("pygments")
pytest.importorskip("pygments.formatters")
pytest.importorskip("pygments.lexers")

CODE = "def f(x):\n    return 'a <b>' + str(x)  # done\n"


def outcome(call: Callable[[], Any]) -> Any:
    try:
        return call()
    except Exception as error:
        return type(error).__name__, str(error).replace("oxiport_", "")


def tokens(items: Any) -> list[Any]:
    return [tuple(str(part) for part in item) if isinstance(item, tuple) else item for item in items]


def make(module: Any, rules: dict[str, Any], base: str = "RegexLexer") -> Any:
    return type("Custom", (getattr(module.lexer, base),), {"tokens": rules})


def wrapped_method(module: Any) -> Any:
    def shout(method: Any) -> Any:
        @functools.wraps(method)
        def wrapper(self: Any, *args: Any, **kwargs: Any) -> Any:
            for at, kind, value in method(self, *args, **kwargs):
                yield at, kind, value.upper()

        return wrapper

    found = []
    for name in ("PythonLexer", "JsonLexer", "YamlLexer"):
        base = getattr(module.lexers, name)
        lexer = type("Shouting", (base,), {"get_tokens_unprocessed": shout(base.get_tokens_unprocessed)})
        found.append(tokens(lexer().get_tokens("a: true")))
    return found


def wrapped_callbacks(module: Any) -> Any:
    kinds, tools = module.token.Token, module.lexer

    def mark(callback: Any) -> Any:
        @functools.wraps(callback)
        def wrapper(lexer: Any, match: Any, context: Any = None) -> Any:
            for at, kind, value in callback(lexer, match, context):
                yield at, kind.Marked, value

        return wrapper

    inner = make(module, {"root": [(".", kinds.Inner)]})
    rules = [
        (r"(\w+)( +)", mark(tools.bygroups(kinds.Name, kinds.Text))),
        (r"\d", tools.bygroups()),
        (r"[(].*?[)]", mark(tools.using(inner))),
    ]
    return tokens(make(module, {"root": rules})().get_tokens("ab  (cd)"))


def mocked_method(module: Any) -> Any:
    lexer = module.lexers.PythonLexer()
    result = [(0, module.token.Name, "x")]
    with mock.patch.object(lexer, "get_tokens_unprocessed", return_value=result):
        first = tokens(lexer.get_tokens("abc"))
    with mock.patch.object(type(lexer), "get_tokens_unprocessed", autospec=True, return_value=result) as method:
        return first, tokens(lexer.get_tokens("abc")), method.call_count


def borrowed_method(module: Any) -> Any:
    lexer = module.lexers.PythonLexer()
    lexer.get_tokens_unprocessed = module.lexers.CssLexer().get_tokens_unprocessed
    return tokens(lexer.get_tokens("a {b: c}"))


def copied_after_use(module: Any) -> Any:
    lexer = module.lexers.CSharpLexer()
    expected = tokens(lexer.get_tokens(CODE))
    return tokens(copy.deepcopy(lexer).get_tokens(CODE)) == expected, bool(copy.deepcopy(lexer._tokens))


def colors_in_turn(module: Any) -> Any:
    class Rainbow(module.formatters.TerminalFormatter):
        def __init__(self, **options: Any) -> None:
            super().__init__(**options)
            self.colors = itertools.cycle(["red", "green", "blue"])

        def _get_color(self, kind: Any) -> str:
            return next(self.colors)

    return module.highlight(CODE, module.lexers.PythonLexer(), Rainbow())


def openers_in_turn(module: Any) -> Any:
    class Openers(dict):  # type: ignore[type-arg]
        count = 0

        def __missing__(self, kind: Any) -> str:
            self.count += 1
            return f"<span id={self.count}>"

    formatter = module.formatters.HtmlFormatter()
    formatter.span_element_openers = Openers()
    return module.highlight(CODE, module.lexers.PythonLexer(), formatter)


def own_escaping(module: Any) -> Any:
    formatter = module.formatters.HtmlFormatter()
    formatter._translate_parts = lambda value: [value.replace(" ", "&nbsp;")]
    return module.highlight(CODE, module.lexers.PythonLexer(), formatter)


def own_style_strings(module: Any) -> Any:
    class Default(dict):  # type: ignore[type-arg]
        def __missing__(self, name: str) -> list[str]:
            return [f"<{name}>", "</>"]

    formatter = module.formatters.Terminal256Formatter()
    formatter.style_string = Default()
    return module.highlight(CODE, module.lexers.PythonLexer(), formatter)


def odd_stacks(module: Any) -> Any:
    kinds, found = module.token.Token, []

    def changes(change: Callable[[Any], None]) -> Any:
        def callback(lexer: Any, match: Any, context: Any) -> Any:
            yield match.start(), kinds.Changed, match.group()
            context.pos = match.end()
            change(context)

        return callback

    def drop(context: Any) -> None:
        context.text = None

    def negative(context: Any) -> None:
        context.pos = -1

    all_changes: list[Any] = [
        *(lambda context: context.stack.append("note"), lambda context: context.stack.append(("x", 1))),
        *(lambda context: context.stack.pop(), lambda context: context.stack.insert(0, "mark"), drop, negative),
        lambda context: setattr(context, "stack", tuple(context.stack)),
        lambda context: setattr(context, "stack", ["root", "in", "root"]),
    ]
    for change, target in itertools.product(all_changes, ("#pop", "#push", "in", None)):
        rule = ("a", changes(change)) if target is None else ("a", changes(change), target)
        rules = {"root": [rule, (".", kinds.Root)], "in": [("c", kinds.C, "#pop"), (".", kinds.In)]}
        lexer = make(module, rules, "ExtendedRegexLexer")()
        found.append(outcome(lambda lexer=lexer: tokens(itertools.islice(lexer.get_tokens("xacb\nb"), 30))))
    return found


def given_stacks(module: Any) -> Any:
    kinds, stack, found = module.token.Token, ["root", "in"], []
    rules = {"root": [(".", kinds.Root)], "in": [(".", kinds.In)]}
    lexer = make(module, rules, "ExtendedRegexLexer")()
    for given in (stack, stack, ("root", "in"), ["in", "note", "root"]):
        context = module.lexer.LexerContext("a\nb", 0, given)
        found.append((tokens(lexer.get_tokens_unprocessed(context=context)), context.stack, context.pos))
    return found, stack


def empty_state(module: Any) -> Any:
    tools, kinds = module.lexer, module.token.Token
    rules = {"root": [(r"\w", tools.using(tools.this, state=())), (r"\s", kinds.Space)]}
    return outcome(lambda: tokens(make(module, rules)().get_tokens(" a")))


def stop_iteration(module: Any) -> Any:
    rules = {"root": [("a", lambda lexer, match: next(iter([]))), (".", module.token.Text)]}
    return outcome(lambda: tokens(make(module, rules)().get_tokens("b a c")))


def lexers_that_vary(module: Any) -> Any:
    tools, kinds, count = module.lexer, module.token.Token, itertools.count()

    class Inner(tools.RegexLexer):
        tokens = {"root": [(".", kinds.Inner)]}

        def __init__(self, **options: Any) -> None:
            super().__init__(**options)
            if next(count) % 2 or options.get("other"):
                self._tokens = type(self)._other

    Inner._other = make(module, {"root": [(".", kinds.Other)]})()._tokens

    def change(lexer: Any, match: Any) -> Any:
        lexer.options["other"] = True
        yield match.start(), kinds.Change, match.group()

    rules = {"root": [("!", change), (r"\w", tools.using(Inner)), (".", kinds.Rest)]}
    return tokens(make(module, rules)().get_tokens("abc!abc"))


def odd_items(module: Any) -> Any:
    kinds = module.token.Token

    def callback(lexer: Any, match: Any) -> Any:
        yield [0, kinds.List, "x"]
        yield None
        yield "abc"

    lexer = make(module, {"root": [("a", callback), (".", kinds.Rest)]})()
    pairs = outcome(lambda: tokens(lexer.get_tokens("a")))
    return [type(item) for item in lexer.get_tokens_unprocessed("ab")], pairs[0]


def freed_classes(module: Any) -> Any:
    class Custom(module.lexer.RegexLexer):
        def callback(lexer: Any, match: Any) -> Any:  # noqa: N805
            assert __class__  # type: ignore[name-defined]  # noqa: F821
            yield match.start(), module.token.Text, match.group()

        tokens = {"root": [("a", callback), (".", module.token.Text)]}

    lexer = Custom()
    lexer.kept = lexer.get_tokens_unprocessed("aba")
    next(lexer.kept)
    kept = weakref.ref(Custom), weakref.ref(lexer), weakref.ref(lexer.kept)
    del Custom, lexer
    gc.collect()
    return [reference() for reference in kept]


def deep_stacks(module: Any) -> Any:
    kinds, found = module.token.Token, []

    def callback(change: Callable[[Any], None]) -> Any:
        def function(lexer: Any, match: Any, context: Any) -> Any:
            yield match.start(), kinds.Called, "/".join(map(str, context.stack[-4:]))
            context.pos = match.end()
            change(context)

        return function

    rules = [
        ("a", callback(lambda context: None)),
        ("b", callback(lambda context: context.stack.extend(["in"] * 40)), "#pop:3"),
        ("c", callback(lambda context: context.stack.insert(-20, "note"))),
        *(("d", kinds.D, "#pop:30"), ("e", kinds.E, ("#pop",) * 18), ("f", kinds.F, "in"), ("g", kinds.G, "#push")),
    ]
    lexer = make(module, {"root": rules, "in": rules}, "ExtendedRegexLexer")()
    for text in ("fffabad", "f" * 50 + "aeafdaddda", "ba\nbaeaea\nb", "bcada", "bcaeaea", "bcabadda", "g" * 40 + "cee"):
        context = module.lexer.LexerContext(text, 0)
        items = outcome(lambda lexer=lexer, context=context: tokens(lexer.get_tokens_unprocessed(context=context)))
        found.append((items, context.stack, context.pos))
    return found


def positions_past_the_end(module: Any) -> Any:
    lexer = make(module, {"root": [("a", module.token.Text)]}, "ExtendedRegexLexer")()
    context = module.lexer.LexerContext("aaaa", 99)
    return tokens(lexer.get_tokens_unprocessed(context=context)), context.pos


def used_while_running(module: Any) -> Any:
    kinds, streams = module.token.Token, []

    def callback(lexer: Any, match: Any) -> Any:
        yield match.start(), kinds.Next, str(outcome(lambda: next(streams[0])))
        yield match.start(), kinds.Close, str(outcome(lambda: streams[0].close()))

    lexer = make(module, {"root": [("a", callback)]})()
    streams.append(lexer.get_tokens_unprocessed("a"))
    return tokens(streams[0])


def look_behind_its_own_group(module: Any) -> Any:
    rules = {"root": [(r"(?<=([ab])\W(?=\1))", module.token.Text)]}
    return outcome(lambda: tokens(make(module, rules)().get_tokens("a a")))


def generators(module: Any) -> Any:
    lexers = [module.lexers.PythonLexer(), module.lexers.JsonLexer(), module.lexers.YamlLexer()]
    streams = [lexer.get_tokens_unprocessed("a: 1") for lexer in lexers]
    streams += [lexer.get_tokens("a: 1") for lexer in lexers]
    streams.append(module.formatters.HtmlFormatter()._format_lines(lexers[0].get_tokens("a\nb")))
    return [
        (type(stream), stream.__qualname__, inspect.getgeneratorstate(stream), str(next(stream)), str(stream.send(1)))
        + (outcome(lambda stream=stream: stream.throw(KeyError("k"))), list(stream))
        for stream in streams
    ]


def late_errors(module: Any) -> Any:
    lexer = module.lexers.PythonLexer()
    streams = [lexer.get_tokens_unprocessed(None), lexer.get_tokens_unprocessed("a", ["nothing"])]
    streams += [module.lexers.JsonLexer().get_tokens_unprocessed(5), module.lexers.RubyLexer().get_tokens_unprocessed()]
    streams.append(module.formatters.HtmlFormatter()._format_lines(None))
    return [outcome(lambda stream=stream: list(stream)) for stream in streams]


def talking_functions(module: Any) -> Any:
    kinds, log = module.token.Token, []

    def callback(lexer: Any, match: Any) -> Any:
        try:
            log.append((yield match.start(), kinds.First, match.group()))
        except KeyError as error:
            log.append((yield match.start(), kinds.Caught, str(error)))
        except GeneratorExit:
            log.append("closed")

    tools = module.lexer
    rules = {"root": [("a", callback), ("b", tools.using(tools.this, state="in")), (".", kinds.Rest)]}
    lexer = make(module, {**rules, "in": [("b", callback)]})()
    for text, talk in itertools.product(
        ("aac", "bbc", "cab"),
        (
            lambda stream: stream.send("hello"),
            lambda stream: stream.throw(KeyError("k")),
            lambda stream: stream.throw(ValueError("v")),
            lambda stream: stream.close(),
        ),
    ):
        for get in (lexer.get_tokens_unprocessed, lexer.get_tokens):
            stream = get(text)
            log.append((str(next(stream)), str(outcome(lambda stream=stream, talk=talk: talk(stream)))))
            log.append(tokens(stream))
    return log


def context_between_tokens(module: Any) -> Any:
    lexers, found = module.lexers, []
    for lexer, text in ((lexers.RubyLexer(), 'x = "a#{b}"\n/c/ =~ d\n'), (lexers.YamlLexer(), "a:\n  - b\n  - c\n")):
        kind = module.lexers.data.YamlLexerContext if text[0] == "a" else module.lexer.LexerContext
        context = kind(text, 0)
        for index, token in enumerate(lexer.get_tokens_unprocessed(context=context)):
            found.append((str(token), str(vars(context))))
            if index == 3:
                context.end -= 4
    return found


def kept_context(module: Any) -> Any:
    kinds, kept, found = module.token.Token, [], []

    def callback(lexer: Any, match: Any, context: Any) -> Any:
        yield match.start(), kinds.Kept, match.group()
        context.pos = match.end()
        kept.append(context if match.group() == "a" else context.stack)

    rules = [("[ab]", callback), ("c", kinds.C, "in"), (".", kinds.Rest)]
    for text in ("xacdc\nc", "xbcdc\nc"):
        lexer = make(module, {"root": rules, "in": rules}, "ExtendedRegexLexer")()
        for token in lexer.get_tokens_unprocessed(text):
            found.append((str(token), str([getattr(item, "__dict__", item) for item in kept])))
            if kept and text[1] == "a":
                kept[-1].end = len(text) - 1
        kept.clear()
    return found


def rules_changed_by_functions(module: Any) -> Any:
    kinds, found = module.token.Token, []

    def add(lexer: Any, match: Any, context: Any = None) -> Any:
        yield match.start(), kinds.Add, match.group()
        lexer._tokens["root"].insert(0, (lambda text, *at: other(text, *at), kinds.Added, None))
        if context:
            context.pos = match.end()

    def swap(lexer: Any, match: Any, context: Any = None) -> Any:
        yield match.start(), kinds.Swap, match.group()
        lexer._tokens["root"] = lexer._tokens["root"][::-1]
        if context:
            context.pos = match.end()

    other = module.lexer.re.compile("b").match
    for base, function, text in itertools.product(
        ("RegexLexer", "ExtendedRegexLexer"), (add, swap), ("ab", "bacbdb", "xxab\nab")
    ):
        rules = {
            "root": [("a", function), ("[bc]", kinds.B), ("c", kinds.C, "#push"), ("d", kinds.D), (r"\w", kinds.W)]
        }
        found.append(tokens(make(module, rules, base)().get_tokens(text)))
    return found


def replaced_helpers(module: Any) -> Any:
    lexers, formatters, found = module.lexers, module.formatters, []
    html, terminal = formatters.html, formatters.terminal

    def show(formatter: Any) -> None:
        found.append(module.highlight(CODE + "$", lexers.PythonLexer(), formatter))
        found.append(module.highlight('{"a": [1]}', lexers.JsonLexer(), formatter))

    count = itertools.count()
    for target, name, new in (
        (html, "_escape", lambda text, quote: text.upper()),
        (html.HtmlFormatter, "_translate_parts", lambda self, text: [text.replace(" ", "_")]),
        (html.HtmlFormatter, "_get_css_classes", lambda self, kind: str(kind)),
        (module.lexer, "Error", module.token.Token.Mistake),
        (lexers.data, "Punctuation", module.token.Token.Mark),
    ):
        with mock.patch.object(target, name, new):
            show(html.HtmlFormatter())
    for target, name, new in (
        (terminal, "ansiformat", lambda color, text: f"<{color}>{text}</>"),
        (terminal.TerminalFormatter, "_get_color", lambda self, kind: ("red", "blue")[next(count) % 2]),
        (module.console, "codes", {**module.console.codes, "blue": "<blue>", "reset": "</>"}),
        (terminal.TerminalFormatter, "_write_lineno", None),
    ):
        with mock.patch.object(target, name, new):
            show(terminal.TerminalFormatter())
    show(html.HtmlFormatter())
    show(terminal.TerminalFormatter())
    return found


def progress_of_the_output(module: Any) -> Any:
    seen, files = [], [io.StringIO()]

    def callback(lexer: Any, match: Any) -> Any:
        seen.append(files[-1].getvalue())
        yield match.start(), module.token.Name, match.group()
        seen.append(files[-1].getvalue())

    class Watch(module.filter.Filter):
        def filter(self, lexer: Any, stream: Any) -> Any:
            for token in stream:
                seen.append(files[-1].getvalue())
                yield token

    lexer = make(module, {"root": [("a", callback), (r"\w", module.token.Keyword), (r"\s", module.token.Text)]})
    for options, name in itertools.product(({}, {"filters": [Watch()]}), ("TerminalFormatter", "Terminal256Formatter")):
        files.append(io.StringIO())
        module.highlight("b c a d\na", lexer(**options), getattr(module.formatters, name)(), files[-1])
    return seen, [file.getvalue() for file in files]


def streams_read_in_parts(module: Any) -> Any:
    found = []
    for name in ("HtmlFormatter", "TerminalFormatter", "LatexFormatter"):
        stream = module.lexers.PythonLexer().get_tokens(CODE)
        first = str([next(stream), next(stream)])
        found.append((first, module.format(stream, getattr(module.formatters, name)()), list(stream)))
    stream = module.lexers.PythonLexer().get_tokens(CODE)
    lines = module.formatters.HtmlFormatter()._format_lines(stream)
    return found, next(lines), str(next(stream)), list(lines)


def version(module: Any) -> Any:
    return module.__version__


@pytest.mark.parametrize(
    "case",
    [
        *(wrapped_method, wrapped_callbacks, mocked_method, borrowed_method, copied_after_use, colors_in_turn),
        *(openers_in_turn, own_escaping, own_style_strings, odd_stacks, given_stacks, empty_state, stop_iteration),
        *(lexers_that_vary, odd_items, freed_classes, deep_stacks, positions_past_the_end, used_while_running),
        *(look_behind_its_own_group, generators, late_errors, talking_functions, context_between_tokens, kept_context),
        *(rules_changed_by_functions, replaced_helpers, progress_of_the_output, streams_read_in_parts, version),
    ],
)
def test_same_after_changes(case: Callable[[Any], Any]) -> None:
    assert outcome(lambda: case(port)) == outcome(lambda: case(original))
