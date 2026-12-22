"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_pygments
import oxiport_pygments.formatters
import oxiport_pygments.lexers

original = pytest.importorskip("pygments")
pytest.importorskip("pygments.formatters")
pytest.importorskip("pygments.lexers")

PYTHON = '''
@dataclass(frozen=True)
class Order(Base):
    """An order of a customer."""

    items: list[Item] = field(default_factory=list)

    def total(self, rate: float = 0.25) -> str:
        # Prices are in cents
        amount = sum(item.price * item.count for item in self.items if item.count > 0)
        return f"{amount * (1 + rate) / 100:.2f} EUR"
'''
JAVASCRIPT = """
export async function load(url, { retries = 3 } = {}) {
  // Try a few times
  for (let i = 0; i < retries; i += 1) {
    const response = await fetch(`${url}?try=${i}`);
    if (response.ok) return response.json();
  }
  throw new Error("Could not load " + url);
}
"""
C = """
/* Add a node to the list. */
static int list_add(struct list *list, const char *name) {
    struct node *node = malloc(sizeof(*node));
    if (node == NULL || list->size >= 0x100) {
        return -1;
    }
    node->name = strdup(name);
    list->nodes[list->size++] = node;
    return 0;
}
"""
JSON = '{"id": 12, "name": "Ann \\u00e9", "tags": ["a", "b"], "price": 1.5e3, "active": true, "next": null}\n'
YAML = """
services:
  web:
    image: "nginx:1.25"  # pinned
    ports: [80, 443]
    environment:
      - DEBUG=false
"""
HTML = '<div class="card" id=main>\n  <!-- note --><a href="/x?a=1&amp;b=2">Link</a>\n  <br/>\n</div>\n'
SHELL = "$ git status --short\n M README.md\n?? new.txt\n$ echo \"$HOME\" | grep -c '/'\n1\n"
HTTP = "GET /items?page=2 HTTP/1.1\nHost: example.com\nAccept: text/html\n\n"
FILES = {
    "python": PYTHON * 60,
    "javascript": JAVASCRIPT * 80,
    "c": C * 80,
    "json": JSON * 200,
    "yaml": YAML * 150,
    "html": HTML * 200,
    "console": SHELL * 200,
}


@pytest.fixture(params=[original, oxiport_pygments], ids=["original", "port"])
def module(request):
    return request.param


@pytest.mark.parametrize("language", FILES)
def test_html(benchmark, module, language):
    lexer = module.lexers.get_lexer_by_name(language)
    benchmark(module.highlight, FILES[language], lexer, module.formatters.HtmlFormatter())


@pytest.mark.parametrize("name", ["TerminalFormatter", "Terminal256Formatter", "LatexFormatter"])
def test_formatter(benchmark, module, name):
    lexer = module.lexers.get_lexer_by_name("python")
    benchmark(module.highlight, FILES["python"], lexer, getattr(module.formatters, name)())


def test_tokens(benchmark, module):
    lexer = module.lexers.get_lexer_by_name("python")
    benchmark(lambda: list(lexer.get_tokens(FILES["python"])))


@pytest.mark.parametrize("text", [PYTHON, "import os\n"], ids=["snippet", "line"])
def test_short(benchmark, module, text):
    lexer = module.lexers.get_lexer_by_name("python")
    benchmark(module.highlight, text, lexer, module.formatters.HtmlFormatter())


def test_http(benchmark, module):
    """The lexer for HTTP is mostly Python code of its own."""
    lexer = module.lexers.get_lexer_by_name("http")
    benchmark(module.highlight, HTTP, lexer, module.formatters.HtmlFormatter())


def test_delphi(benchmark, module):
    """The lexer for Delphi does not use rules, so it stays the original Python code."""
    lexer = module.lexers.get_lexer_by_name("delphi")
    text = "procedure Add(const Name: string);\nbegin\n  { note } Count := Count + 1;\nend;\n" * 100
    benchmark(lambda: list(lexer.get_tokens(text)))


def test_guess(benchmark, module):
    benchmark(module.lexers.guess_lexer, PYTHON)


def test_first_use(benchmark, module):
    name = module.__name__
    script = (
        f"from {name} import highlight; from {name}.lexers import PythonLexer; "
        f"from {name}.formatters import HtmlFormatter; highlight('a = 1', PythonLexer(), HtmlFormatter())"
    )
    benchmark.pedantic(subprocess.run, ([sys.executable, "-c", script],), {"check": True}, rounds=10)
