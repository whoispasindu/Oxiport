"""Whole programs: versions, other programs that import `tinycss2`, and several interpreters."""

from __future__ import annotations

import importlib
import subprocess
import sys
from importlib.metadata import version

import pytest

import oxiport_tinycss2

WORK = """
import oxiport_tinycss2 as port
text = "@media print { a > b:hover { color: RED !important; width: calc(1px + 2%) } } /* c */ p { margin: 0 }"
rules = port.parse_stylesheet(text)
print(port.serialize(rules) == text, rules)
print([port.serialize(rule.content) for rule in rules if rule.type.endswith("rule")])
print(port.parse_declaration_list("color: red; top: 1px")[2].value[1].int_value)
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
import oxiport_tinycss2

sys.modules["tinycss2"] = oxiport_tinycss2
for found in pkgutil.walk_packages(oxiport_tinycss2.__path__, "oxiport_tinycss2."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
"""

PROGRAM = """
import tinycss2
from tinycss2 import color3
from tinycss2.ast import IdentToken

token = tinycss2.parse_one_component_value("red")
print(isinstance(token, IdentToken), color3.parse_color(token).red, IdentToken.__module__)
"""


def run(*arguments: str) -> bytes:
    result = subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True, check=False)
    assert result.returncode == 0, result.stderr
    return result.stdout


def test_versions():
    assert oxiport_tinycss2.__version__ == "1.5.1"
    assert oxiport_tinycss2.__oxiport_version__ == version("oxiport-tinycss2")
    assert importlib.import_module("oxiport_tinycss2._core").__version__ == oxiport_tinycss2.__oxiport_version__


def test_other_programs():
    assert run("-c", RECIPE + PROGRAM).split() == [b"True", b"1.0", b"oxiport_tinycss2.ast"]


def test_the_original_is_not_imported():
    code = "import sys, oxiport_tinycss2; print([name for name in sys.modules if name.startswith('tinycss2')])"
    assert run("-c", code).strip() == b"[]"


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if (kind, order) == ("isolated", "other main other") and sys.version_info[:2] in ((3, 12), (3, 13)):
        pytest.skip("Python itself crashes in such a program, also if it only imports the original")
    code = WORK + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.startswith(b"True")
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()
