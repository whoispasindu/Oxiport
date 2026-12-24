"""Whole programs: the command, other people's extensions, and several interpreters."""

from __future__ import annotations

import subprocess
import sys

import pytest

WORK = """
import oxiport_markdown as port
for _ in range(3):
    print(port.markdown("# a *b*\\n\\n* c[^1]\\n\\n[^1]: d", extensions=["extra", "toc"]))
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
import oxiport_markdown

sys.modules["markdown"] = oxiport_markdown
for found in pkgutil.walk_packages(oxiport_markdown.__path__, "oxiport_markdown."):
    if not found.name.endswith("__main__"):
        sys.modules[found.name[8:]] = importlib.import_module(found.name)
"""

EXTENSION = """
import sys
from markdown import Markdown, markdown
from markdown.extensions import Extension
from markdown.inlinepatterns import SimpleTagInlineProcessor

class Strike(Extension):
    def extendMarkdown(self, md):
        md.inlinePatterns.register(SimpleTagInlineProcessor(r"()~~(.*?)~~", "del"), "del", 175)

print(markdown("~~a~~ *b*", extensions=[Strike(), "extra", "markdown.extensions.toc"]))
print(Markdown.__module__)
"""


def run(*arguments: str, data: bytes = b"") -> bytes:
    result = subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True, input=data, check=False)
    assert result.returncode == 0, result.stderr
    return result.stdout


def test_command():
    assert run("-m", "oxiport_markdown", "-x", "toc", "-o", "html", data=b"# a\n\nb  \nc") == (
        b'<h1 id="a">a</h1>\n<p>b<br>\nc</p>'
    )


@pytest.mark.parametrize("arguments", [[], ["-x", "extra"], ["-x", "nope", "-q"], ["--version"], ["--help"]])
@pytest.mark.usefixtures("original")
def test_command_like_the_original(arguments: list[str]):
    results = []
    for library in ("markdown", "oxiport_markdown"):
        command = [sys.executable, "-X", "utf8", "-m", library, *arguments]
        result = subprocess.run(command, capture_output=True, input=b"# a\n\n*b*", check=False)
        results.append((result.returncode, result.stdout.replace(b"oxiport_markdown", b"markdown")))
    assert results[0] == results[1]


def test_other_peoples_extensions():
    lines = run("-c", RECIPE + EXTENSION).decode().split()
    assert lines == ["<p><del>a</del>", "<em>b</em></p>", "oxiport_markdown.core"]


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
