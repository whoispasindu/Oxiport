"""Compares the port with the original library on fixed random seeds."""

from __future__ import annotations

import collections
import copy
import logging
import math
import random
from collections.abc import Callable
from types import ModuleType
from typing import Any

import pytest
from langchain_core.documents import Document

import oxiport_langchain_text_splitters as port

SEEDS = (0, 1, 2, 3, 4)
CASES_PER_SEED = 100
WORDS = [
    "a",
    "word",
    "Hello",
    "é",
    "名前",
    "😀",
    "foo_bar",
    "x" * 12,
    "class",
    "def",
    "function",
    "if",
    "End Sub",
    "Public Sub ",
    "1.5",
    "$",
    "$$",
    "<div>",
    "<h1>",
    "</p>",
    "<Foo a=1>",
    "&&",
    "||",
    "<>",
    "ß",
    "İ",
]
SPACE = [
    " ",
    " ",
    " ",
    "\n",
    "\n",
    "\n\n",
    "\n\n\n",
    "\t",
    "\r\n",
    "\r",
    "\x0b",
    "\x0c",
    "\x1c",
    "\x1f",
    "\x85",
    "\xa0",
    "\u2003",
    "\u2028",
    "\u200b",
    "\u3000",
    "  ",
]
LINES = [
    "# Title",
    "## Sub",
    "### Deep # x",
    "#",
    "##",
    "#No",
    "# ",
    "#\tx",
    " # in",
    "####### seven",
    "```",
    "```python",
    "``` a ``` b",
    "~~~",
    "~~~x",
    "~~~~",
    "---",
    "----",
    "***",
    "*****",
    "___",
    "- item",
    "",
    "",
    " ",
    "\x00# nul",
    "# a\x07b",
    "\u200b# zero",
    "# é\u200b",
    "**Bold**",
    "***B***",
    "text",
    "  spaced  ",
    "|a|",
    "#\xa0x",
    "\ufeff# bom",
    "\\section{x}",
    "\\begin{itemize}",
    "=====",
    ".. note",
    "class A:",
    "def f():",
    "\tdef g():",
    "function x() {",
    "const a = 1",
    "Public Sub X()",
    "End Sub",
    "IF X",
    "PROCEDURE DIVISION.",
]
SEPS = ["\n\n", "\n", " ", "", ".", "a", "é", "\n\n\n", ", ", "  ", "😀", "\\", "+", "(", "x*", "\r\n"]
REGEX = [
    r"\n+",
    r"(?=\n)",
    r"(?<=\n)",
    r"(?<!a)\n",
    r"(?!b) ",
    r"[ .]",
    r"(a)",
    r"(\n)(\s)",
    r"\s",
    r"^",
    r"x*",
    "(",
    "[",
    r"\b",
    "a|b",
    r"\.",
    "\n",
    r"$",
    ".",
]
HEADERS_POOL = [
    ("#", "H1"),
    ("##", "H2"),
    ("###", "H3"),
    ("####", "H1"),
    ("**", "B"),
    ("", "E"),
    ("-", "Dash"),
    ("#", None),
    ("***", "BB"),
    ("# T", "T"),
]
ODD_JSON = [
    {1: "a"},
    {"t": (1, 2)},
    {"n": math.nan},
    {"s": "\ud800"},
    {"b": 10**5000},
    {"o": collections.OrderedDict(a=1)},
    [1],
    None,
    5,
    {"x": {1, 2}},
    {None: {"a": 1}},
]


def _make_encoding() -> Any:
    try:
        import tiktoken
    except ImportError:
        return None
    ranks = {bytes([i]): i for i in range(256)}
    for i, pair in enumerate([b"he", b"ll", b"  ", b"\n\n", b"wo", b"rd", b"word", b"##", b"xx"]):
        ranks[pair] = 256 + i
    return tiktoken.Encoding("tiny", pat_str=r"\w+|\s+|[^\w\s]+", mergeable_ranks=ranks, special_tokens={"<h1>": 999})


@pytest.fixture
def patched_tiktoken(monkeypatch: pytest.MonkeyPatch) -> bool:
    """Patches tiktoken with a tiny encoding when tiktoken is installed."""
    enc = _make_encoding()
    if enc is None:
        return False
    import tiktoken

    monkeypatch.setattr(tiktoken, "get_encoding", lambda _name: enc)
    return True


def _random_text(rng: random.Random) -> str:
    size = rng.choice([0, 1, 3, 10, 40, 150])
    kind = rng.random()
    if kind < 0.45:
        made = "".join(rng.choice(WORDS) + rng.choice(SPACE) for _ in range(size))
    elif kind < 0.85:
        made = "".join(
            rng.choice(LINES)
            + (" " + rng.choice(WORDS) if rng.random() < 0.4 else "")
            + rng.choice(["\n", "\n", "\n", "\n", "\r\n", "\n\n"])
            for _ in range(size)
        )
    else:
        made = "".join(rng.choice([*WORDS, *SPACE, *LINES, "\n"]) for _ in range(size))
    if rng.random() < 0.02:
        made += rng.choice(["\ud800", "\udfff\n"])
    return made.rstrip("\n") if rng.random() < 0.3 else made


def _common_opts(rng: random.Random, has_tiktoken: bool) -> dict[str, Any]:
    size = rng.choice([1, 2, 5, 10, 20, 50, 100, 400])
    opts: dict[str, Any] = {
        "chunk_size": size,
        "chunk_overlap": rng.choice([0, 0, size // 5, size // 2, size]),
    }
    if rng.random() < 0.5:
        opts["keep_separator"] = rng.choice([True, False, "start", "end", "other", 1, 0, None, ""])
    if rng.random() < 0.2:
        opts["strip_whitespace"] = rng.choice([False, True, 0])
    if rng.random() < 0.3:
        opts["add_start_index"] = True
    if rng.random() < 0.04:
        opts["chunk_size"] = float(size) + 0.5
    if rng.random() < 0.15:
        choices = ["words", "half", "float", "utf8"]
        if has_tiktoken:
            choices.extend(["tok", "tok"])
        opts["length"] = rng.choice(choices)
    return opts


def _build(lib: ModuleType, cls_name: str, opts: dict[str, Any], calls: list[str], special: Any) -> Any:
    def words(text: str) -> int:
        calls.append(text)
        return len(text.split())

    lengths = {
        "words": words,
        "half": lambda t: len(t) // 2,
        "float": lambda t: len(t) / 4,
        "utf8": lambda t: len(t.encode("utf-8", "replace")),
    }
    data = dict(opts)
    length = data.pop("length", None)
    cls = getattr(lib, cls_name)
    if length == "tok":
        return cls.from_tiktoken_encoder(disallowed_special=special, **data)
    if length:
        data["length_function"] = lengths[length]
    return cls(**data)


def _show(value: Any) -> Any:
    if isinstance(value, Document):
        return ("D", value.page_content, _show(value.metadata))
    if isinstance(value, dict):
        return (type(value).__name__, [(_show(k), _show(v)) for k, v in value.items()])
    if isinstance(value, list | tuple):
        return (type(value).__name__, [_show(item) for item in value])
    return (type(value).__name__, repr(value))


def _run(
    work: Callable[[ModuleType, list[str]], Any],
    lib: ModuleType,
    caplog: pytest.LogCaptureFixture,
) -> tuple[Any, list[tuple[str, str, str]], list[str]]:
    calls: list[str] = []
    caplog.clear()
    with caplog.at_level(logging.WARNING, logger="langchain_text_splitters"):
        try:
            made: Any = ("ok", _show(work(lib, calls)))
        except Exception as err:
            made = ("error", type(err).__name__, str(err).replace("oxiport_langchain", "langchain"))
    logs = [
        (rec.name, rec.levelname, rec.getMessage())
        for rec in caplog.records
        if rec.name.startswith("langchain_text_splitters")
    ]
    return made, logs, calls


def _assert_same(
    original: ModuleType,
    work: Callable[[ModuleType, list[str]], Any],
    caplog: pytest.LogCaptureFixture,
    about: Any,
) -> None:
    expected = _run(work, original, caplog)
    actual = _run(work, port, caplog)
    assert expected == actual, ascii(about)[:2000]


def _meta(rng: random.Random) -> dict[Any, Any]:
    return rng.choice(
        [{}, {"source": "a"}, {"a": [1, {"b": None}], 1: 2}, {"d": (1, [2])}, {"o": collections.OrderedDict(a=[1])}]
    )


def _json_value(rng: random.Random, depth: int) -> Any:
    kind = rng.random()
    if depth <= 0 or kind < 0.45:
        return rng.choice(
            [
                None,
                True,
                False,
                0,
                -12,
                10**20,
                1.5,
                1e300,
                -0.0,
                1e16,
                "",
                "abc",
                "é",
                "😀",
                'q"\\\n\x7f\x00',
                "x" * 30,
                math.inf,
                5e-324,
            ]
        )
    count = rng.choice([0, 1, 2, 3, 5, 8])
    if kind < 0.8:
        keys = ["a", "b", "key", "é", "long" * 5, "0", "1", "x\n", str(rng.randrange(99))]
        return {rng.choice(keys): _json_value(rng, depth - 1) for _ in range(count)}
    return [_json_value(rng, depth - 1) for _ in range(count)]


@pytest.mark.parametrize("seed", SEEDS)
def test_recursive_and_documents(
    original: ModuleType,
    caplog: pytest.LogCaptureFixture,
    patched_tiktoken: bool,
    seed: int,
) -> None:
    """Matches recursive splitters and create_documents on random inputs."""
    rng = random.Random(seed)
    classes = [
        "RecursiveCharacterTextSplitter",
        "MarkdownTextSplitter",
        "LatexTextSplitter",
        "PythonCodeTextSplitter",
        "JSFrameworkTextSplitter",
    ]
    for _ in range(CASES_PER_SEED):
        opts = _common_opts(rng, patched_tiktoken)
        text = _random_text(rng)
        texts = [text, _random_text(rng)]
        metas = [_meta(rng), _meta(rng)] if rng.random() < 0.7 else None
        cls_name = rng.choice(classes)
        special = rng.choice(["all", ()])
        if cls_name == "RecursiveCharacterTextSplitter" and rng.random() < 0.6:
            regex = rng.random() < 0.4
            opts["separators"] = [rng.choice(REGEX if regex else SEPS) for _ in range(rng.randrange(5))]
            if regex:
                opts["is_separator_regex"] = True
        if cls_name == "JSFrameworkTextSplitter" and opts.get("length") == "tok":
            opts.pop("length")
        _assert_same(
            original,
            lambda lib, calls, c=cls_name, o=opts, t=text, s=special: _build(lib, c, o, calls, s).split_text(t),
            caplog,
            (seed, cls_name, opts, text),
        )
        _assert_same(
            original,
            lambda lib, calls, c=cls_name, o=opts, ts=texts, m=metas, s=special: _build(
                lib, c, o, calls, s
            ).create_documents(ts, m),
            caplog,
            (seed, cls_name, opts, texts, metas),
        )


@pytest.mark.parametrize("seed", SEEDS)
def test_language(original: ModuleType, caplog: pytest.LogCaptureFixture, seed: int) -> None:
    """Matches from_language across supported languages."""
    rng = random.Random(seed)
    langs = [lang for lang in original.Language if lang.value != "perl"]
    for _ in range(CASES_PER_SEED):
        opts = _common_opts(rng, False)
        opts.pop("length", None)
        text = _random_text(rng)
        lang = rng.choice(langs)
        _assert_same(
            original,
            lambda lib, _calls, la=lang, o=opts, t=text: lib.RecursiveCharacterTextSplitter.from_language(
                lib.Language(la.value), **o
            ).split_text(t),
            caplog,
            (seed, lang, opts, text),
        )


@pytest.mark.parametrize("seed", SEEDS)
def test_character_and_merge(
    original: ModuleType,
    caplog: pytest.LogCaptureFixture,
    patched_tiktoken: bool,
    seed: int,
) -> None:
    """Matches CharacterTextSplitter.split_text and _merge_splits."""
    rng = random.Random(seed)
    for _ in range(CASES_PER_SEED):
        opts = _common_opts(rng, patched_tiktoken)
        text = _random_text(rng)
        regex = rng.random() < 0.4
        opts["separator"] = rng.choice(REGEX if regex else SEPS)
        if regex:
            opts["is_separator_regex"] = True
        special = rng.choice(["all", ()])
        _assert_same(
            original,
            lambda lib, calls, o=opts, t=text, s=special: _build(lib, "CharacterTextSplitter", o, calls, s).split_text(
                t
            ),
            caplog,
            (seed, opts, text),
        )
        parts = [rng.choice([*WORDS, *SPACE, ""]) for _ in range(rng.randrange(30))]
        sep = rng.choice(SEPS)
        merge_opts = {k: v for k, v in opts.items() if "separator" not in k}
        _assert_same(
            original,
            lambda lib, calls, o=merge_opts, p=parts, sp=sep, s=special: _build(
                lib, "CharacterTextSplitter", o, calls, s
            )._merge_splits(p, sp),
            caplog,
            (seed, merge_opts, parts, sep),
        )


@pytest.mark.parametrize("seed", SEEDS)
def test_headers(original: ModuleType, caplog: pytest.LogCaptureFixture, seed: int) -> None:
    """Matches MarkdownHeaderTextSplitter with standard and custom headers."""
    rng = random.Random(seed)
    for _ in range(CASES_PER_SEED):
        text = _random_text(rng)
        on = rng.sample(HEADERS_POOL, rng.randrange(5)) if rng.random() < 0.5 else HEADERS_POOL[:3]
        opts: dict[str, Any] = {
            "return_each_line": rng.random() < 0.3,
            "strip_headers": rng.random() < 0.5,
        }
        if rng.random() < 0.15:
            opts["custom_header_patterns"] = {"**": 1, "***": 2}
        _assert_same(
            original,
            lambda lib, _calls, h=on, o=opts, t=text: lib.MarkdownHeaderTextSplitter(h, **o).split_text(t),
            caplog,
            (seed, on, opts, text),
        )


@pytest.mark.parametrize("seed", SEEDS)
def test_syntax(original: ModuleType, caplog: pytest.LogCaptureFixture, seed: int) -> None:
    """Matches ExperimentalMarkdownSyntaxTextSplitter results and mutated state."""
    rng = random.Random(seed)
    for _ in range(CASES_PER_SEED):
        text = _random_text(rng)
        on = rng.sample(HEADERS_POOL, rng.randrange(5)) if rng.random() < 0.5 else HEADERS_POOL[:3]
        headers = None if len(on) % 2 else on
        opts = {"return_each_line": rng.random() < 0.3, "strip_headers": rng.random() < 0.5}

        def run_syntax(lib: ModuleType, _calls: list[str], h: Any = headers, o: dict[str, Any] = opts, t: str = text):
            splitter = lib.ExperimentalMarkdownSyntaxTextSplitter(h, **o)
            first = splitter.split_text(t)
            saved = copy.deepcopy(first)
            second = splitter.split_text(t + "x")
            return [
                saved,
                second is splitter.chunks,
                first is second,
                splitter.current_header_stack,
                splitter.current_chunk,
                splitter.chunks,
            ]

        _assert_same(original, run_syntax, caplog, (seed, headers, opts, text))


@pytest.mark.parametrize("seed", SEEDS)
def test_json(original: ModuleType, caplog: pytest.LogCaptureFixture, seed: int) -> None:
    """Matches RecursiveJsonSplitter outputs and input mutation behavior."""
    rng = random.Random(seed)
    for _ in range(CASES_PER_SEED):
        data = _json_value(rng, rng.choice([2, 3, 4])) if rng.random() < 0.9 else rng.choice(ODD_JSON)
        if rng.random() < 0.8 and type(data) is not dict:
            data = {"k": data, "z": _json_value(rng, 2)}
        if rng.random() < 0.1 and type(data) is dict:
            data["odd"] = rng.choice(ODD_JSON)
        sizes = (rng.choice([10, 30, 60, 200, 1000]), rng.choice([None, 0, 10, 50]))
        convert = rng.random() < 0.4
        ensure_ascii = rng.random() < 0.5

        def run_json(
            lib: ModuleType,
            _calls: list[str],
            a: tuple[int, int | None] = sizes,
            c: bool = convert,
            e: bool = ensure_ascii,
            raw: Any = data,
        ) -> Any:
            splitter = lib.RecursiveJsonSplitter(*a)
            cloned = copy.deepcopy(raw)
            chunks = splitter.split_json(cloned, convert_lists=c)
            return [
                chunks,
                cloned,
                splitter.split_text(cloned, convert_lists=c, ensure_ascii=e),
                splitter.create_documents([cloned], c, e, [{"a": [1]}]),
            ]

        _assert_same(original, run_json, caplog, (seed, sizes, convert, ensure_ascii, data))
