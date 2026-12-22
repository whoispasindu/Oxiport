"""Whole programs: in several interpreters, and with changes to the library."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import PackageNotFoundError, version

import pytest

WORK = r"""
import LIB
ROWS = [["spam-and-eggs", 41.9999, None], ["e\ngg", "451.0", 1234567], ["<a> & b", 0.1, 3]]
def show(**options):
    for name in ["simple", "grid", "html", "latex", "pretty", "colon_grid"]:
        print(LIB.tabulate(ROWS, ["name", "price", "count"], tablefmt=name, **options))
show()
show(maxcolwidths=6, showindex="always", intfmt=",")
try:
    LIB.tabulate(5)
except TypeError as error:
    print(error, LIB.__version__)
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

CHANGES = {
    "replaced functions": WORK
    + r"""
old, LIB._format = LIB._format, lambda *a, **k: old(*a, **k) + "!"
show()
LIB._format = old
show()
LIB._visible_width = lambda text: 7
show()
""",
    "replaced settings": WORK
    + r"""
LIB.MIN_PADDING = 0
LIB.PRESERVE_WHITESPACE = True
LIB.WIDE_CHARS_MODE = False
show()
LIB.LATEX_ESCAPE_RULES["g"] = "G"
LIB.multiline_formats = {}
show()
""",
    "replaced formats": WORK
    + r"""
LIB._table_formats["simple"] = LIB._table_formats["grid"]._replace(padding=3)
LIB._table_formats["grid"] = LIB.simple_separated_format(" ; ")
show()
del LIB._table_formats["pretty"]
show()
""",
    "replaced wrapper": WORK
    + r"""
old = LIB._CustomTextWrap._len
LIB._CustomTextWrap._len = staticmethod(lambda text: 2 * old(text))
show(maxcolwidths=8)
LIB._CustomTextWrap._len = staticmethod(old)
import textwrap
textwrap.TextWrapper._split = lambda self, text: list(text)
show(maxcolwidths=8)
""",
    "replaced classes": WORK
    + r"""
class Html(LIB.JupyterHTMLStr):
    def __str__(self):
        return "html"
LIB.JupyterHTMLStr = Html
show()
print(type(LIB.tabulate([[1]], tablefmt="html")).__name__)
""",
}


def run(code: str, *arguments: str) -> str:
    command = [sys.executable, "-X", "utf8", "-c", code, *arguments]
    result = subprocess.run(command, capture_output=True, text=True, encoding="utf-8")
    assert result.returncode == 0, result.stderr
    return result.stdout


def has_original() -> bool:
    try:
        return bool(version("tabulate"))
    except PackageNotFoundError:
        return False


def test_versions():
    code = "import LIB; print(LIB.__version__, LIB.__oxiport_version__)"
    upstream, own = run(code.replace("LIB", "oxiport_tabulate")).split()
    assert upstream == "0.10.0"
    assert own == version("oxiport-tabulate")


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    code = WORK.replace("LIB", "oxiport_tabulate") + "sys = __import__('sys'); sys.stdout.flush()"
    first, second, third, rest = run(INTERPRETERS, code, kind, order).split("=====\n")
    assert first.strip()
    assert first == second == third
    assert not rest.strip()


@pytest.mark.skipif(not has_original(), reason="compares with the original")
@pytest.mark.parametrize("name", ["nothing", *CHANGES])
def test_changed_library(name: str):
    code = CHANGES.get(name, WORK)
    ours = run(code.replace("LIB", "oxiport_tabulate")).replace("oxiport_tabulate", "tabulate")
    assert ours == run(code.replace("LIB", "tabulate"))
