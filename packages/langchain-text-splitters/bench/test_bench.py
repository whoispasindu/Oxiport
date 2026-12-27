"""Benchmarks of the port against the original on the same inputs."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_langchain_text_splitters as port

_PARAGRAPH = (
    "Software engineering benefits from clear specifications, small modular functions, "
    "and thorough tests that verify behavior on typical and edge-case inputs alike. "
    "When systems stay simple, developers can reason about latency, memory, and safety.\n\n"
)
PROSE_100K = _PARAGRAPH * 410
SHORT_300 = PROSE_100K[:300]
_PY_BLOCK = (
    "class Service:\n"
    "    def __init__(self, name: str) -> None:\n"
    "        self.name = name\n\n"
    "    def run(self, items: list[str]) -> list[str]:\n"
    "        return [item.strip().lower() for item in items if item]\n\n\n"
)
PY_CODE = _PY_BLOCK * 120
_MD_BLOCK = (
    "# Section\n\n"
    "Intro paragraph explaining the topic with clear details and examples.\n\n"
    "## Subsection\n\n"
    "More text follows here to keep sections balanced and realistic.\n\n"
    "```python\n"
    "def greet(name: str) -> str:\n"
    "    return f'hello {name}'\n"
    "```\n\n"
    "---\n\n"
)
MD_15K = _MD_BLOCK * 60
MD_60K = MD_15K * 4
JSON_30K = {
    f"item_{i}": {
        "title": f"Record number {i} with sample text",
        "tags": ["alpha", "beta", "gamma", "delta"],
        "metrics": {"count": i, "ratio": 1.25, "active": i % 2 == 0},
        "notes": "Plain descriptive text repeated for realistic JSON payload size.",
    }
    for i in range(130)
}
_HTML_BLOCK = (
    "<h1>Heading</h1>"
    "<p>Paragraph with readable text about splitting HTML documents.</p>"
    "<h2>Subheading</h2>"
    "<p>Additional details under the nested section header.</p>"
)
HTML_DOC = f"<html><body>{_HTML_BLOCK * 60}</body></html>"
DOC_TEXTS = [PROSE_100K[:20_000]] * 3
DOC_METAS = [{"source": f"doc-{i}", "tags": ["a", "b"]} for i in range(3)]


@pytest.fixture(params=["original", "port"])
def module(request: pytest.FixtureRequest):
    """Yields the original library and the port in turn."""
    if request.param == "port":
        return port
    return pytest.importorskip("langchain_text_splitters")


def _often(work, *args):
    def repeat():
        for _ in range(100):
            work(*args)

    return repeat


def test_recursive_100k_1000_200(benchmark, module) -> None:
    """Splits 100 KB of prose into 1000-character chunks with 200 overlap."""
    splitter = module.RecursiveCharacterTextSplitter(chunk_size=1000, chunk_overlap=200)
    benchmark(splitter.split_text, PROSE_100K)


def test_recursive_100k_500_100(benchmark, module) -> None:
    """Splits 100 KB of prose into 500-character chunks with 100 overlap."""
    splitter = module.RecursiveCharacterTextSplitter(chunk_size=500, chunk_overlap=100)
    benchmark(splitter.split_text, PROSE_100K)


def test_recursive_short_300(benchmark, module) -> None:
    """Splits a short 300-character text repeatedly."""
    splitter = module.RecursiveCharacterTextSplitter(chunk_size=100, chunk_overlap=20)
    benchmark(_often(splitter.split_text, SHORT_300))


def test_from_language_python(benchmark, module) -> None:
    """Splits Python code with from_language."""
    splitter = module.RecursiveCharacterTextSplitter.from_language(
        module.Language.PYTHON, chunk_size=1000, chunk_overlap=100
    )
    benchmark(splitter.split_text, PY_CODE)


def test_from_language_markdown(benchmark, module) -> None:
    """Splits Markdown with from_language."""
    splitter = module.RecursiveCharacterTextSplitter.from_language(
        module.Language.MARKDOWN, chunk_size=1000, chunk_overlap=100
    )
    benchmark(splitter.split_text, MD_60K)


def test_character_splitter(benchmark, module) -> None:
    """Splits 100 KB of prose with CharacterTextSplitter."""
    splitter = module.CharacterTextSplitter(separator="\n\n", chunk_size=1000, chunk_overlap=200)
    benchmark(splitter.split_text, PROSE_100K)


def test_recursive_tiktoken(benchmark, module, monkeypatch: pytest.MonkeyPatch) -> None:
    """Splits prose using a tiny tiktoken encoding for token lengths."""
    tiktoken = pytest.importorskip("tiktoken")
    ranks = {bytes([i]): i for i in range(256)}
    for i, pair in enumerate([b"he", b"ll", b"  ", b"\n\n", b"wo", b"rd", b"word", b"##", b"xx"]):
        ranks[pair] = 256 + i
    enc = tiktoken.Encoding("tiny", pat_str=r"\w+|\s+|[^\w\s]+", mergeable_ranks=ranks, special_tokens={"<h1>": 999})
    monkeypatch.setattr(tiktoken, "get_encoding", lambda _name: enc)
    splitter = module.RecursiveCharacterTextSplitter.from_tiktoken_encoder(chunk_size=120, chunk_overlap=20)
    benchmark(splitter.split_text, PROSE_100K[:15_000])


def test_create_documents(benchmark, module) -> None:
    """Creates documents with copied metadata and start indices."""
    splitter = module.RecursiveCharacterTextSplitter(chunk_size=1000, chunk_overlap=200, add_start_index=True)
    benchmark(splitter.create_documents, DOC_TEXTS, DOC_METAS)


def test_markdown_headers_15k(benchmark, module) -> None:
    """Splits 15 KB of Markdown with MarkdownHeaderTextSplitter."""
    splitter = module.MarkdownHeaderTextSplitter([("#", "H1"), ("##", "H2")])
    benchmark(splitter.split_text, MD_15K)


def test_markdown_syntax_60k(benchmark, module) -> None:
    """Splits 60 KB of Markdown with ExperimentalMarkdownSyntaxTextSplitter."""
    splitter = module.ExperimentalMarkdownSyntaxTextSplitter([("#", "H1"), ("##", "H2")])
    benchmark(splitter.split_text, MD_60K)


def test_json_30k_convert_lists(benchmark, module) -> None:
    """Splits 30 KB of nested JSON data with list conversion."""
    splitter = module.RecursiveJsonSplitter(max_chunk_size=1000, min_chunk_size=500)
    benchmark(splitter.split_json, JSON_30K, True)


def test_own_length_function(benchmark, module) -> None:
    """Splits prose with a custom Python word-count length function."""
    splitter = module.RecursiveCharacterTextSplitter(
        chunk_size=150, chunk_overlap=25, length_function=lambda text: len(text.split())
    )
    benchmark(splitter.split_text, PROSE_100K)


def test_html_headers(benchmark, module) -> None:
    """Splits HTML with HTMLHeaderTextSplitter, which runs in Python in both."""
    pytest.importorskip("bs4")
    splitter = module.HTMLHeaderTextSplitter([("h1", "H1"), ("h2", "H2")])
    benchmark(splitter.split_text, HTML_DOC)


def test_import(benchmark, module) -> None:
    """Starts Python and runs one split call in a subprocess."""
    code = (
        f"import {module.__name__} as lib; "
        "lib.RecursiveCharacterTextSplitter(chunk_size=100, chunk_overlap=20).split_text('a ' * 100)"
    )
    benchmark.pedantic(subprocess.run, ([sys.executable, "-c", code],), {"check": True}, rounds=10)
