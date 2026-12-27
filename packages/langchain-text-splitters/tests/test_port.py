"""Tests of the port alone with fixed expected values."""

from __future__ import annotations

import copy
import importlib
import logging
import pickle
import threading
import time
from pathlib import Path
from types import SimpleNamespace

import pytest
import tomllib
from langchain_core.documents import Document

import oxiport_langchain_text_splitters as port
from oxiport_langchain_text_splitters import _fast, base, character


def _pyproject_version() -> str:
    data = tomllib.loads((Path(__file__).parents[1] / "pyproject.toml").read_text(encoding="utf-8"))
    return data["project"]["version"]


def _nested_dict(depth: int) -> dict[str, object]:
    value: object = "leaf"
    for _ in range(depth):
        value = {"a": value}
    return value


def _tiny_encoding() -> object:
    tiktoken = pytest.importorskip("tiktoken")
    ranks = {bytes([i]): i for i in range(256)}
    for i, pair in enumerate([b"he", b"ll", b"  ", b"\n\n", b"wo", b"rd", b"word", b"##", b"xx"]):
        ranks[pair] = 256 + i
    return tiktoken.Encoding("tiny", pat_str=r"\w+|\s+|[^\w\s]+", mergeable_ranks=ranks, special_tokens={"<h1>": 999})


def test_version_and_module_attributes() -> None:
    """Checks port version metadata matches pyproject.toml."""
    expected = _pyproject_version()
    assert port.__oxiport_version__ == expected
    assert _fast.version == expected
    assert port.__name__ == "oxiport_langchain_text_splitters"


def test_fixed_expected_results() -> None:
    """Checks exact outputs for the main splitters."""
    char = port.CharacterTextSplitter(separator="\n\n", chunk_size=10, chunk_overlap=0)
    assert char.split_text("aaa\n\nbbb\n\nccc") == ["aaa\n\nbbb", "ccc"]

    rec = port.RecursiveCharacterTextSplitter(chunk_size=10, chunk_overlap=2)
    assert rec.split_text("one two\nthree four\nfive") == ["one two", "three", "four", "five"]

    rec_end = port.RecursiveCharacterTextSplitter(chunk_size=10, chunk_overlap=2, keep_separator="end")
    assert rec_end.split_text("aaa bbb ccc") == ["aaa bbb", "ccc"]

    meta = {"src": "doc"}
    docs = rec.create_documents(["alpha beta gamma"], [meta])
    assert docs == [
        Document(page_content="alpha beta", metadata={"src": "doc"}),
        Document(page_content="gamma", metadata={"src": "doc"}),
    ]
    indexed = port.RecursiveCharacterTextSplitter(chunk_size=10, chunk_overlap=0, add_start_index=True)
    assert [d.metadata for d in indexed.create_documents(["alpha beta gamma"], [meta])] == [
        {"src": "doc", "start_index": 0},
        {"src": "doc", "start_index": 11},
    ]
    assert meta == {"src": "doc"}

    headers = port.MarkdownHeaderTextSplitter([("#", "H1"), ("##", "H2")])
    assert headers.split_text("# Title\n\nIntro\n\n## Sub\n\nBody") == [
        Document(page_content="Intro", metadata={"H1": "Title"}),
        Document(page_content="Body", metadata={"H1": "Title", "H2": "Sub"}),
    ]

    syntax = port.ExperimentalMarkdownSyntaxTextSplitter([("#", "H1"), ("##", "H2")])
    assert syntax.split_text("# Title\nIntro\n```python\nx = 1\n```\n") == [
        Document(page_content="Intro\n", metadata={"H1": "Title"}),
        Document(page_content="```python\nx = 1\n```\n", metadata={"Code": "python", "H1": "Title"}),
    ]

    js = port.RecursiveJsonSplitter(max_chunk_size=30, min_chunk_size=10)
    assert js.split_json({"a": "1234567890", "b": "abcdefghij"}) == [{"a": "1234567890"}, {"b": "abcdefghij"}]
    assert js.split_json({"a": [1, 2]}, convert_lists=True) == [{"a": {"0": 1, "1": 2}}]
    assert js.split_json(None) == []


def test_rust_handles_ordinary_calls() -> None:
    """Checks every Rust entry point directly returns a value for ordinary input."""
    rec = port.RecursiveCharacterTextSplitter(chunk_size=10, chunk_overlap=0)
    char = port.CharacterTextSplitter(separator="\n\n", chunk_size=10, chunk_overlap=0)
    headers = port.MarkdownHeaderTextSplitter([("#", "H1")])
    syntax = port.ExperimentalMarkdownSyntaxTextSplitter([("#", "H1")])
    js = port.RecursiveJsonSplitter(max_chunk_size=60, min_chunk_size=20)
    assert _fast.library.merge(rec, ["alpha", "beta", "gamma"], " ") == ["alpha beta", "gamma"]
    assert _fast.library.split_once(char, "a\n\nb\n\nc") is not None
    assert _fast.library.split(rec, "a\nb\nc", ["\n\n", "\n", " ", ""]) is not None
    assert _fast.library.split_headers(headers, "# Title\n\nBody") == [("Body", {"H1": "Title"})]
    assert _fast.library.split_syntax(syntax, "# Title\nBody\n") is not None
    assert _fast.library.lists_to_dicts(js, {"a": [1, 2]}) == {"a": {"0": 1, "1": 2}}
    assert _fast.library.split_json(js, {"a": "x", "b": "y"}) is not None
    assert _fast.library.deepcopy({"a": [1, {"b": True}]}) == {"a": [1, {"b": True}]}


def test_rust_declines_unusual_inputs() -> None:
    """Checks Rust returns None for inputs that must run in Python."""

    class MyStr(str):
        pass

    seps = ["\n", " ", ""]
    rec = port.RecursiveCharacterTextSplitter(chunk_size=10, chunk_overlap=0)
    char = port.CharacterTextSplitter(chunk_size=10, chunk_overlap=0)
    headers = port.MarkdownHeaderTextSplitter([("#", "H1")])
    custom_headers = port.MarkdownHeaderTextSplitter([("#", "H1"), ("**", "B")], custom_header_patterns={"**": 1})
    syntax = port.ExperimentalMarkdownSyntaxTextSplitter([("#", "H1")])
    js = port.RecursiveJsonSplitter(max_chunk_size=100, min_chunk_size=50)

    own_len = port.RecursiveCharacterTextSplitter(chunk_size=10, chunk_overlap=0, length_function=lambda t: len(t))
    float_size = port.RecursiveCharacterTextSplitter(chunk_size=10.5, chunk_overlap=0)
    odd_keep = port.RecursiveCharacterTextSplitter(chunk_size=10, chunk_overlap=0, keep_separator=1)
    odd_keep_char = port.CharacterTextSplitter(chunk_size=10, chunk_overlap=0, keep_separator=1)

    assert _fast.library.split(own_len, "a b", seps) is None
    assert _fast.library.merge(own_len, ["a", "b"], " ") is None
    assert _fast.library.split(float_size, "a b", seps) is None
    assert _fast.library.merge(float_size, ["a", "b"], " ") is None
    assert _fast.library.split(odd_keep, "a b", seps) is None
    assert _fast.library.split_once(odd_keep_char, "a\n\nb") is None
    assert _fast.library.split(rec, "\ud800", seps) is None
    assert _fast.library.split_once(char, "\ud800") is None
    assert _fast.library.split_headers(headers, "\ud800") is None
    assert _fast.library.split_syntax(syntax, "\ud800") is None
    assert _fast.library.split(rec, MyStr("a b"), seps) is None
    assert _fast.library.split_once(char, MyStr("a\n\nb")) is None
    assert _fast.library.split_headers(headers, MyStr("# A\nB")) is None
    assert _fast.library.split_syntax(syntax, MyStr("# A\nB")) is None
    assert _fast.library.split_headers(custom_headers, "**Title**\nbody") is None
    assert _fast.library.split_json(js, {"t": (1, 2)}) is None
    assert _fast.library.split_json(js, {1: "a"}) is None
    deep = _nested_dict(205)
    assert _fast.library.split_json(js, deep) is None
    assert _fast.library.lists_to_dicts(js, deep) is None
    assert _fast.library.deepcopy(deep) is None


def test_tiktoken_measures_each_short_text_once(monkeypatch: pytest.MonkeyPatch) -> None:
    """Checks from_tiktoken_encoder splits text and caches repeated short pieces."""
    enc = _tiny_encoding()
    import tiktoken

    seen: list[str] = []

    def encode(text: str, **kwargs: object) -> list[int]:
        seen.append(text)
        return enc.encode(text, **kwargs)

    monkeypatch.setattr(tiktoken, "get_encoding", lambda _name: SimpleNamespace(encode=encode, decode=enc.decode))
    splitter = port.RecursiveCharacterTextSplitter.from_tiktoken_encoder(chunk_size=4, chunk_overlap=1)
    chunks = splitter.split_text("word word word\nword word word\n" * 10)
    assert chunks
    assert len(seen) == len(set(seen))
    assert len(seen) < 10


def test_chunk_size_warning_is_logged(caplog: pytest.LogCaptureFixture) -> None:
    """Checks oversized chunks emit the expected warning on the base logger."""
    splitter = port.CharacterTextSplitter(chunk_size=5, chunk_overlap=0)
    with caplog.at_level(logging.WARNING, logger="langchain_text_splitters.base"):
        chunks = splitter._merge_splits(["x" * 12, "y"], " ")
    assert chunks == ["x" * 12, "y"]
    assert "Created a chunk of size 12, which is longer than the specified 5" in caplog.text


def test_monkeypatched_split_helper(monkeypatch: pytest.MonkeyPatch) -> None:
    """Checks patching character._split_text_with_regex is noticed and used."""
    monkeypatch.setattr(character, "_split_text_with_regex", lambda *_args, **_kwargs: ["patched"])
    rec = port.RecursiveCharacterTextSplitter(chunk_size=10, chunk_overlap=0)
    char = port.CharacterTextSplitter(chunk_size=10, chunk_overlap=0)
    assert _fast.library.split(rec, "a b", [" ", ""]) is None
    assert rec.split_text("a b") == ["patched"]
    assert char.split_text("a\n\nb") == ["patched"]


def test_subclasses_use_own_methods() -> None:
    """Checks subclasses overriding internal hooks are respected."""
    seen: list[object] = []

    class OwnMerge(port.RecursiveCharacterTextSplitter):
        def _merge_splits(self, splits: object, separator: str) -> list[str]:
            return ["own:" + "|".join(splits)]

    class OwnJoin(port.CharacterTextSplitter):
        def _join_docs(self, docs: list[str], separator: str) -> str | None:
            return "joined:" + separator.join(docs)

    class OwnSplit(port.RecursiveCharacterTextSplitter):
        def _split_text(self, text: str, separators: list[str]) -> list[str]:
            return ["custom:" + text]

    class OwnSyntax(port.ExperimentalMarkdownSyntaxTextSplitter):
        def _match_header(self, line: str) -> object:
            seen.append(line)
            return super()._match_header(line)

    class OwnHeaders(port.MarkdownHeaderTextSplitter):
        def _is_custom_header(self, line: str, sep: str) -> bool:
            seen.append((line, sep))
            return super()._is_custom_header(line, sep)

    class OwnJson(port.RecursiveJsonSplitter):
        def _json_size(self, data: dict[str, object]) -> int:
            seen.append(data)
            return super()._json_size(data)

    assert OwnMerge(chunk_size=5, chunk_overlap=0, keep_separator=False).split_text("a b") == ["own:a|b"]
    assert OwnJoin(separator=",", chunk_size=10, chunk_overlap=0).split_text("a,b") == ["joined:a,b"]
    assert OwnSplit(chunk_size=10, chunk_overlap=0).split_text("hello") == ["custom:hello"]
    assert OwnSyntax([("#", "H1")]).split_text("# Title\nBody\n") == [
        Document(page_content="Body\n", metadata={"H1": "Title"})
    ]
    assert "# Title\n" in seen
    seen.clear()
    assert OwnHeaders([("#", "H1")]).split_text("# Title\n\nBody") == [
        Document(page_content="Body", metadata={"H1": "Title"})
    ]
    assert seen
    seen.clear()
    assert OwnJson(max_chunk_size=100, min_chunk_size=50).split_json({"a": 1}) == [{"a": 1}]
    assert seen


def test_pickle_and_copy() -> None:
    """Checks main splitter objects survive pickling and copying."""
    cases = [
        (port.CharacterTextSplitter(separator="\n", chunk_size=20, chunk_overlap=5), "alpha\nbeta\ngamma"),
        (port.RecursiveCharacterTextSplitter(chunk_size=20, chunk_overlap=5), "alpha beta gamma delta"),
        (port.MarkdownHeaderTextSplitter([("#", "H1"), ("##", "H2")]), "# A\n\ntext\n\n## B\n\nmore"),
        (port.ExperimentalMarkdownSyntaxTextSplitter([("#", "H1")]), "# A\ntext\n"),
        (port.RecursiveJsonSplitter(max_chunk_size=60, min_chunk_size=20), {"a": "1234", "b": "5678"}),
    ]
    for splitter, sample in cases:
        method = "split_json" if isinstance(splitter, port.RecursiveJsonSplitter) else "split_text"
        expected = getattr(splitter, method)(sample)
        for clone in (pickle.loads(pickle.dumps(splitter)), copy.copy(splitter), copy.deepcopy(splitter)):
            assert getattr(clone, method)(sample) == expected


def test_threads() -> None:
    """Checks concurrent calls in 8 threads return identical chunks."""
    splitter = port.RecursiveCharacterTextSplitter(chunk_size=100, chunk_overlap=20)
    text = "Words and sentences for parallel splitting tests.\n\n" * 500
    expected = splitter.split_text(text)
    results: list[list[str]] = []
    threads = [threading.Thread(target=lambda: results.append(splitter.split_text(text))) for _ in range(8)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert results == [expected] * 8


def test_deep_nesting() -> None:
    """Checks deeply nested JSON and separator chains finish cleanly."""
    deep_json = _nested_dict(250)
    js = port.RecursiveJsonSplitter(max_chunk_size=3000, min_chunk_size=1000)
    assert js.split_json(deep_json) == [deep_json]

    seps = [f"s{i}_" for i in range(205)] + [""]
    text = "".join(f"s{i}_" for i in range(205)) + "end"
    rec = port.RecursiveCharacterTextSplitter(separators=seps, chunk_size=5, chunk_overlap=0, keep_separator=False)
    assert _fast.library.split(rec, text, seps) is None
    assert rec.split_text(text) == ["end"]


def test_long_input_time_limit() -> None:
    """Checks splitting 500 KB of prose finishes well within a generous limit."""
    text = "A paragraph of words and sentences for splitting tests. " * 9000
    splitter = port.RecursiveCharacterTextSplitter(chunk_size=1000, chunk_overlap=200)
    start = time.perf_counter()
    chunks = splitter.split_text(text)
    elapsed = time.perf_counter() - start
    assert elapsed < 5.0
    assert chunks
    assert all(len(chunk) <= 1000 for chunk in chunks)


def test_imported_submodules_are_no_change() -> None:
    """Python adds a module of a package to the package, which must not stop the Rust code."""
    importlib.import_module("json.tool")
    splitter = port.RecursiveJsonSplitter(max_chunk_size=60, min_chunk_size=20)
    assert _fast.library.split_json(splitter, {"a": 1}) == [{"a": 1}]


def test_json_size_of_delete_character() -> None:
    """JSON text has six characters for it, so the second entry does not fit into the first chunk."""
    splitter = port.RecursiveJsonSplitter(max_chunk_size=24, min_chunk_size=0)
    assert splitter.split_json({"k": "v", "a": "\x7f\x7f"}) == [{"k": "v"}, {"a": "\x7f\x7f"}]


def test_rust_handles_huggingface_tokenizers(monkeypatch: pytest.MonkeyPatch) -> None:
    """Checks that the length function of from_huggingface_tokenizer is known to Rust."""

    class Tokenizer:
        def tokenize(self, text: str) -> list[str]:
            return text.split()

    monkeypatch.setattr(base, "_import_pretrained_tokenizer_base", lambda: Tokenizer)
    splitter = port.RecursiveCharacterTextSplitter.from_huggingface_tokenizer(
        Tokenizer(), chunk_size=2, chunk_overlap=0
    )
    monkeypatch.undo()
    assert _fast.library.split(splitter, "a b c", [" ", ""]) == ["a b", "c"]
