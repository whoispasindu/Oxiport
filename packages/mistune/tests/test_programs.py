"""Whole programs: the command, nbconvert's way to use the library, and several interpreters."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import version

import pytest

import oxiport_mistune

WORK = """
import oxiport_mistune as port
for _ in range(3):
    print(port.html("# a *b*\\n\\n* c[^1]\\n\\n[^1]: d"))
"""

INTERPRETERS = """
import sys
try:
    import _interpreters as interpreters
except ImportError:
    import _xxsubinterpreters as interpreters

def create(kind):
    if kind == "isolated":
        return interpreters.create()
    try:
        return interpreters.create("legacy")
    except TypeError:
        return interpreters.create(isolated=False)

code, kind, order = sys.argv[1:]
for place in order.split():
    if place == "main":
        exec(code, {"__name__": "__main__"})
    else:
        interpreters.run_string(create(kind), code)
    print("=====", flush=True)
"""

RECIPE = """
import importlib, pkgutil, sys
import oxiport_mistune

sys.modules["mistune"] = oxiport_mistune
for found in pkgutil.walk_packages(oxiport_mistune.__path__, "oxiport_mistune."):
    if not found.name.endswith("__main__"):
        sys.modules[found.name[8:]] = importlib.import_module(found.name)
"""

PLUGIN = """
from mistune import HTMLRenderer, InlineParser, Markdown, create_markdown
from mistune.directives import Admonition, RSTDirective

class Inline(InlineParser):
    pass

def dots(inline, m, state):
    state.append_token({"type": "text", "raw": "\\u2026"})
    return m.end()

def plugin(md):
    md.inline.register("dots", r"\\.\\.\\.", dots, before="link")

md = create_markdown(plugins=[plugin, "table", "mistune.plugins.url.url", RSTDirective([Admonition()])])
print(ascii(md("a... http://b.c")))
print(Markdown(HTMLRenderer(), inline=Inline())("*a*"), Markdown.__module__)
"""


def run(*arguments: str, data: bytes = b"") -> bytes:
    result = subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True, input=data, check=False)
    assert result.returncode == 0, result.stderr
    return result.stdout


def test_versions():
    assert oxiport_mistune.__version__ == "3.4.0"
    assert oxiport_mistune.__oxiport_version__ == version("oxiport-mistune")
    assert oxiport_mistune._plan._core.__version__ == oxiport_mistune.__oxiport_version__


def test_command():
    assert run("-m", "oxiport_mistune", "-m", "a *b*").split() == [b"<p>a", b"<em>b</em></p>"]


@pytest.mark.parametrize(
    "arguments", [[], ["-m", "~~a~~"], ["-m", "a", "-r", "rst"], ["-p", "nope"], ["--version"], ["--help"]]
)
@pytest.mark.usefixtures("original")
def test_command_like_the_original(arguments: list[str]):
    results = []
    for library in ("mistune", "oxiport_mistune"):
        command = [sys.executable, "-X", "utf8", "-m", library, *arguments]
        result = subprocess.run(command, capture_output=True, input=b"# a\n\n*b*", check=False)
        results.append((result.returncode, "".join(result.stdout.decode().replace("oxiport_", "").split())))
    assert results[0] == results[1]


def test_other_peoples_plugins():
    lines = run("-c", RECIPE + PLUGIN).decode().splitlines()
    assert lines == [
        "'<p>a\\u2026 <a href=\"http://b.c\">http://b.c</a></p>\\n'",
        "<p><em>a</em></p>",
        " oxiport_mistune.markdown",
    ]


def test_nbconvert():
    pytest.importorskip("nbconvert")
    code = """
from nbconvert.filters.markdown_mistune import markdown2html_mistune
text = "# a $b$\\n\\n$$\\nc_d_e\\n$$\\n\\n| x |\\n|---|\\n| `y` |\\n\\n```python\\nz = 1\\n```\\n"
print(ascii(markdown2html_mistune(text)))
"""
    assert run("-c", RECIPE + code) == run("-c", code)


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if (kind, order) == ("isolated", "other main other") and sys.version_info[:2] in ((3, 12), (3, 13)):
        pytest.skip("Python itself crashes in such a program, also if it only imports the original")
    code = WORK + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.count(b"\n") > 3
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()
