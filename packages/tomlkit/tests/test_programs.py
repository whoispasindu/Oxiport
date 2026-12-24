"""Whole programs: versions, other programs that import `tomlkit`, and several interpreters."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import version

import pytest

import oxiport_tomlkit

WORK = """
import oxiport_tomlkit as port
text = "a = 1 # b\\n[c]\\nd = [1, 1979-05-27]\\n[[e]]\\nf = 'g'\\n[c.h]\\ni = {j = true}\\n" + "k = 1\\n" * 1
text += "".join(f"[t{number}]\\nx = 1\\n" for number in range(30))
document = port.parse(text)
print(document.as_string() == text, document.unwrap())
print(port.dumps({"a": [1, {"b": "c"}], "d": {"e": 1.5}}))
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
import oxiport_tomlkit

sys.modules["tomlkit"] = oxiport_tomlkit
for found in pkgutil.walk_packages(oxiport_tomlkit.__path__, "oxiport_tomlkit."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
"""

PROGRAM = """
import tomlkit
from tomlkit.items import Table
from tomlkit.toml_file import TOMLFile

document = tomlkit.parse("[a]\\nb = 1\\n")
print(isinstance(document["a"], Table), Table.__module__, TOMLFile.__module__)
"""


def run(*arguments: str) -> bytes:
    result = subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True, check=False)
    assert result.returncode == 0, result.stderr
    return result.stdout


def test_versions():
    assert oxiport_tomlkit.__version__ == "0.15.3"
    assert oxiport_tomlkit.__oxiport_version__ == version("oxiport-tomlkit")
    assert oxiport_tomlkit._fast._core.__version__ == oxiport_tomlkit.__oxiport_version__


def test_other_programs():
    assert run("-c", RECIPE + PROGRAM).split() == [b"True", b"oxiport_tomlkit.items", b"oxiport_tomlkit.toml_file"]


def test_the_original_is_not_imported():
    code = "import sys, oxiport_tomlkit; print([name for name in sys.modules if name.startswith('tomlkit')])"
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
