"""Whole programs: the command, and several interpreters."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import version

import pytest

WORK = """
import LIB
fake = LIB.Faker(["en_US", "de_DE"])
LIB.Faker.seed(3)
for _ in range(3):
    print(fake.name(), fake.random_int(), fake.numerify("##%$"), fake.lexify(), fake.ipv4())
one = LIB.Faker()
one.seed_instance(5)
print(one.name(), one.text(), one.sentence(), one.word(), one.random_elements(["a", "b", "c"], unique=True))
try:
    one.random_int(2, 1)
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
    code = "import oxiport_faker; print(oxiport_faker.__oxiport_version__, oxiport_faker.__version__)"
    assert run("-c", code).decode().split() == [version("oxiport-faker"), "40.83.0"]


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    crashes = sys.version_info < (3, 13) or (order == "other main other" and sys.version_info < (3, 14))
    if kind == "isolated" and crashes:
        pytest.skip("Python itself fails in such a program, also with the original")
    code = WORK.replace("LIB", "oxiport_faker") + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.count(b"\n") > 3
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()


def test_command():
    command = ["-m", "oxiport_faker", "--seed", "7", "-r", "3", "-l", "de_DE", "name"]
    first = run(*command)
    assert first == run(*command)
    assert len(first.split()) >= 6


def test_command_documents_one_provider():
    output = run("-m", "oxiport_faker", "--seed", "7", "faker.providers.color")
    assert b"faker.providers.color" in output


def test_same_output_as_the_original():
    pytest.importorskip("faker")
    ours = run("-c", WORK.replace("LIB", "oxiport_faker"))
    assert ours == run("-c", WORK.replace("LIB", "faker"))
