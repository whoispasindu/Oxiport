"""Benchmark the original and Rust paths on the same LaTeX and Unicode."""

from importlib import import_module

import pytest

import oxiport_pylatexenc as port
import oxiport_pylatexenc.latex2text
import oxiport_pylatexenc.latexencode

NAME = r"Zoë \textbf{Faist}"
SECTION = (
    "\\section{A small example}\n"
    "The area is $\\pi r^2$. % explain the formula\n"
    "\\begin{itemize}\n\\item An example\n\\item Another example\n\\end{itemize}\n"
)
ARTICLE = SECTION * (4096 // len(SECTION))
WORDS = "Several ordinary words appear in short sentences. " * 80
MIXED = "Zoë Faist paid €4 for café & tea — α + β. " * 25
ASCII = "A plain English sentence with letters and punctuation. " * 20


@pytest.fixture(scope="session")
def original():
    library = pytest.importorskip("pylatexenc")
    for name in ("latexwalker", "latex2text", "latexencode"):
        import_module(f"pylatexenc.{name}")
    return library


@pytest.mark.parametrize("which", ["original", "port"])
@pytest.mark.parametrize(
    ("operation", "source"),
    [
        ("nodes", NAME),
        ("nodes", ARTICLE),
        ("nodes", WORDS),
        ("nodes", r"\textbf{an unfinished group"),
        ("text", NAME),
        ("text", ARTICLE),
        ("encode", "Zoë Faist"),
        ("encode", MIXED),
        ("encode", ASCII),
    ],
    ids=[
        "nodes-name",
        "nodes-article",
        "nodes-words",
        "nodes-error",
        "text-name",
        "text-article",
        "encode-name",
        "encode-mixed",
        "encode-ascii",
    ],
)
def test_bench(benchmark, original, which, operation, source):
    module = port if which == "port" else original
    if operation == "nodes":
        benchmark(lambda: module.latexwalker.LatexWalker(source).get_latex_nodes())
    elif operation == "text":
        benchmark(module.latex2text.LatexNodes2Text().latex_to_text, source)
    else:
        benchmark(module.latexencode.UnicodeToLatexEncoder().unicode_to_latex, source)
