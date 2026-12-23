"""Whole programs: the command, and several interpreters."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import version

import pytest

WORK = """
import io
import LIB
print(LIB.loads("{a: 1, 'b': [x, 2.50,], c: tru"), LIB.repair_json("[1, 2 é", ensure_ascii=False, indent=1))
print(LIB.repair_json("```json {a: 'b'} ```", logging=True))
print(LIB.load(io.StringIO("{'a': 'b' 'c': 3")))
for options in [{"strict": True}, {"schema_repair_mode": "salvage"}, {"bogus": 1}]:
    try:
        LIB.repair_json("{a: 1, a: 2", **options)
    except Exception as error:
        print(type(error).__name__, error)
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


def run(*arguments: str, data: bytes = b"") -> bytes:
    result = subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True, input=data)
    assert result.returncode == 0, result.stderr
    return result.stdout


def test_version():
    assert run(
        "-c", "import oxiport_json_repair; print(oxiport_json_repair.__oxiport_version__)"
    ).decode().strip() == version("oxiport-json-repair")


@pytest.mark.parametrize("arguments", [[], ["--indent", "0"], ["--ensure_ascii"], ["--strict"], ["--bogus"]])
def test_command(arguments: list[str]):
    pytest.importorskip("json_repair")
    data = "{a: 'é', b: [1, 2".encode()
    results = []
    for library in ("json_repair", "oxiport_json_repair"):
        command = [sys.executable, "-X", "utf8", "-m", library, *arguments]
        result = subprocess.run(command, capture_output=True, input=data, check=False)
        results.append((result.returncode, result.stdout, result.stderr.count(b"Error")))
    assert results[0] == results[1]


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if (kind, order) == ("isolated", "other main other") and sys.version_info[:2] in ((3, 12), (3, 13)):
        pytest.skip("Python itself crashes in such a program, also if it only imports the original")
    code = WORK.replace("LIB", "oxiport_json_repair") + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.count(b"\n") > 3
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()


def test_same_output_as_the_original():
    pytest.importorskip("json_repair")
    ours = run("-c", WORK.replace("LIB", "oxiport_json_repair"))
    assert ours == run("-c", WORK.replace("LIB", "json_repair"))


@pytest.mark.parametrize(
    "change",
    [
        "json.loads = lambda text: 'other'",
        "json.loads = {'[1.5]': 'other'}.get",
        "json.JSONDecoder = lambda **options: None; json.loads = lambda text: 'other'",
        "json._default_decoder = json.JSONDecoder(parse_float=lambda text: 'other')",
        "json.dumps = lambda value: 'other'",
        "json._default_encoder = json.JSONEncoder(default=str, indent=1)",
    ],
)
def test_json_replaced_before_the_import(change: str):
    pytest.importorskip("json_repair")
    code = f"import json; {change}; import LIB; print(LIB.loads('[1.5]'), LIB.repair_json('[1.5'))"
    assert run("-c", code.replace("LIB", "oxiport_json_repair")) == run("-c", code.replace("LIB", "json_repair"))


def test_long_text_in_another_interpreter():
    code = """import oxiport_json_repair as port
print(len(port.repair_json("[{\u201ck]:1 " + "\u201ck]:1 " * 8000)) > 0, flush=True)"""
    assert run("-c", INTERPRETERS, code, "shared", "other").split() == [b"True", b"====="]
