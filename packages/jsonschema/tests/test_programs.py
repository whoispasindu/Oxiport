"""Whole programs: the command, Ctrl+C, small stacks and several interpreters."""

from __future__ import annotations

import json
import subprocess
import sys
from importlib.metadata import version

import pytest

import oxiport_jsonschema

WORK = """
import oxiport_jsonschema as port
schema = {"type": "object", "properties": {"a": {"type": "integer", "minimum": 2}}, "required": ["b"]}
for value in ({"a": 1}, {"a": 3, "b": 0}, 1):
    print(port.Draft202012Validator(schema).is_valid(value))
    print([error.message for error in port.Draft7Validator(schema).iter_errors(value)])
port.validate({"b": 1}, schema)
"""

INTERPRETERS = """
import sys
try:
    import _interpreters as interpreters
except ImportError:
    import _xxsubinterpreters as interpreters

def create():
    try:
        return interpreters.create("legacy")
    except TypeError:
        return interpreters.create(isolated=False)

code, order = sys.argv[1:]
for place in order.split():
    if place == "main":
        exec(code, {"__name__": "__main__"})
    else:
        interpreters.run_string(create(), code)
    print("=====", flush=True)
"""

INTERRUPT = """
import _thread, threading, time
import oxiport_jsonschema as port

schema = {"items": {"anyOf": [{"type": "string"}, {"minimum": 3}, {"required": ["a"]}, {"enum": [1, 2]}]}}
validator = port.Draft202012Validator(schema)
data = [2] * 3_000_000
threading.Timer(0.2, _thread.interrupt_main).start()
try:
    while True:
        validator.is_valid(data)
except KeyboardInterrupt:
    print("stopped")
"""

SMALL_STACK = """
import sys, threading
import oxiport_jsonschema as port

schema = {"$ref": "#/$defs/a", "$defs": {"a": {"items": {"allOf": [{"$ref": "#/$defs/a"}]}, "maxItems": 1}}}

def work():
    for depth in (5, 20, 400):
        value = []
        for _ in range(depth):
            value = [value]
        try:
            print(depth, port.Draft202012Validator(schema).is_valid(value), flush=True)
        except RecursionError:
            print(depth, "RecursionError", flush=True)

threading.stack_size(256 * 1024)
thread = threading.Thread(target=work)
thread.start()
thread.join()
"""


def run(*arguments: str) -> str:
    command = [sys.executable, "-X", "utf8", *arguments]
    result = subprocess.run(command, capture_output=True, encoding="utf-8", check=False)
    assert result.returncode == 0, result.stderr
    return result.stdout


def test_versions():
    with pytest.warns(DeprecationWarning, match="__version__"):
        assert oxiport_jsonschema.__version__ == "4.26.0"
    assert oxiport_jsonschema.__oxiport_version__ == version("oxiport-jsonschema")


def command(library: str, *arguments: str) -> tuple[int, str, str]:
    result = subprocess.run(
        [sys.executable, "-W", "ignore", "-X", "utf8", "-m", library, *arguments],
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    return result.returncode, result.stdout, result.stderr.replace("oxiport_", "")


@pytest.mark.parametrize("instance", ["1", '"a"', "{", '{"a": 1}'])
@pytest.mark.usefixtures("original")
def test_command_like_the_original(tmp_path, instance: str):
    (tmp_path / "schema.json").write_text(json.dumps({"type": ["string", "object"]}), encoding="utf-8")
    (tmp_path / "instance.json").write_text(instance, encoding="utf-8")
    arguments = ["-i", str(tmp_path / "instance.json"), str(tmp_path / "schema.json")]
    assert command("oxiport_jsonschema", *arguments) == command("jsonschema", *arguments)


def test_command():
    assert command("oxiport_jsonschema", "--version")[:2] == (0, "4.26.0\n")


def test_interrupt():
    assert run("-c", INTERRUPT) == "stopped\n"


def test_small_stack():
    """The original has no room for the deepest value with some versions of Python, which end then."""
    result = subprocess.run([sys.executable, "-c", SMALL_STACK], capture_output=True, encoding="utf-8", check=False)
    assert result.stdout.splitlines()[:2] == ["5 True", "20 True"]


def run_interpreters(library: str, order: str) -> tuple[int, str]:
    code = WORK.replace("oxiport_jsonschema", library)
    command = [sys.executable, "-X", "utf8", "-c", INTERPRETERS, code, order]
    result = subprocess.run(command, capture_output=True, encoding="utf-8", check=False)
    return result.returncode, result.stdout


@pytest.mark.parametrize("order", ["other", "main other main", "other main other"])
@pytest.mark.usefixtures("original")
def test_subinterpreters_like_the_original(order: str):
    """With some versions of Python, `rpds` can not be imported again, so that both libraries stop."""
    assert run_interpreters("oxiport_jsonschema", order) == run_interpreters("jsonschema", order)


def test_one_subinterpreter():
    code, output = run_interpreters("oxiport_jsonschema", "other")
    assert (code, output.count("\n") > 5) == (0, True)


RECIPE = """
import importlib, sys
import oxiport_jsonschema

sys.modules["jsonschema"] = oxiport_jsonschema
for name in ("_format", "_keywords", "_legacy_keywords", "_types", "_utils", "exceptions", "protocols", "validators"):
    sys.modules[f"jsonschema.{name}"] = importlib.import_module(f"oxiport_jsonschema.{name}")

import jsonschema.validators
from jsonschema import Draft7Validator, _keywords
from jsonschema.exceptions import best_match
same = jsonschema.validators.extend is oxiport_jsonschema.validators.extend
print(Draft7Validator.__module__, same, _keywords.__name__)
"""


def test_other_packages_can_use_the_port():
    assert run("-c", RECIPE).split() == ["oxiport_jsonschema.validators", "True", "oxiport_jsonschema._keywords"]
