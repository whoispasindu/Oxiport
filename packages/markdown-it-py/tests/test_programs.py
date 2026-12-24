"""Whole programs: the command, Ctrl+C, several interpreters and other people's plugins."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import version

import pytest

import oxiport_markdown_it

WORK = """
import oxiport_markdown_it as port
for _ in range(3):
    print(port.MarkdownIt().render("# a *b*\\n\\n[c]\\n\\n[c]: d"))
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

INTERRUPT = """
import _thread, threading
import oxiport_markdown_it as port
text = "a *b* [c](d) `e` " * 200_000
md = port.MarkdownIt()
threading.Timer(0.05, _thread.interrupt_main).start()
try:
    for _ in range(1000):
        md.render(text)
except KeyboardInterrupt:
    print("stopped")
"""

# A program that lets everything that imports the original get the port.
RECIPE = """
import importlib, pkgutil, sys
import oxiport_markdown_it

sys.modules["markdown_it"] = oxiport_markdown_it
for found in pkgutil.walk_packages(oxiport_markdown_it.__path__, "oxiport_markdown_it."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
"""

PLUGINS = """
from markdown_it import MarkdownIt
from mdit_py_plugins.anchors import anchors_plugin
from mdit_py_plugins.colon_fence import colon_fence_plugin
from mdit_py_plugins.container import container_plugin
from mdit_py_plugins.deflist import deflist_plugin
from mdit_py_plugins.dollarmath import dollarmath_plugin
from mdit_py_plugins.footnote import footnote_plugin
from mdit_py_plugins.front_matter import front_matter_plugin
from mdit_py_plugins.tasklists import tasklists_plugin

text = '''---
a: 1
---
# Title *x*

- [x] done[^1]

Term
: Definition $a_1$

::: note
"inside" [l](http://é.com)
:::

[^1]: foot
'''
for preset in ("commonmark", "default"):
    md = MarkdownIt(preset, {"typographer": True})
    for plugin in (front_matter_plugin, footnote_plugin, deflist_plugin, tasklists_plugin, dollarmath_plugin,
                   colon_fence_plugin, anchors_plugin):
        md.use(plugin)
    md.use(container_plugin, "note")
    env = {}
    print(ascii(md.render(text, env)))
    print(ascii([token.as_dict() for token in md.parse(text)]))
"""


def run(*arguments: str, data: bytes = b"") -> bytes:
    result = subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True, input=data, check=False)
    assert result.returncode == 0, result.stderr
    return result.stdout


def test_versions() -> None:
    assert oxiport_markdown_it.__version__ == "4.4.0"
    assert oxiport_markdown_it.__oxiport_version__ == version("oxiport-markdown-it-py")


def test_command(tmp_path) -> None:
    path = tmp_path / "a.md"
    path.write_text("# é *b*", encoding="utf-8")
    assert run("-m", "oxiport_markdown_it.cli.parse", str(path)).strip() == "<h1>é <em>b</em></h1>".encode()


def test_interrupt() -> None:
    assert run("-c", INTERRUPT).strip() == b"stopped"


def test_other_peoples_plugins() -> None:
    pytest.importorskip("mdit_py_plugins")
    pytest.importorskip("markdown_it")
    assert run("-c", RECIPE + PLUGINS) == run("-c", PLUGINS)


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str) -> None:
    if (kind, order) == ("isolated", "other main other") and sys.version_info[:2] in ((3, 12), (3, 13)):
        pytest.skip("Python itself crashes in such a program, also if it only imports the original")
    code = WORK + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.count(b"\n") > 3
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()
