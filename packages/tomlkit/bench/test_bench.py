"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_tomlkit

original = pytest.importorskip("tomlkit")

PROJECT = """[build-system]
requires = ["hatchling>=1.26"]
build-backend = "hatchling.build"

[project]
name = "example"  # the name on PyPI
version = "1.4.2"
description = "An example of a project file"
readme = "README.md"
requires-python = ">=3.9"
license = { text = "MIT" }
authors = [{ name = "A. Writer", email = "writer@example.com" }]
classifiers = [
    "Development Status :: 5 - Production/Stable",
    "Intended Audience :: Developers",
    "Programming Language :: Python :: 3",
]
dependencies = [
    "httpx>=0.27",
    "pydantic>=2.7,<3",  # models
    "rich",
]

[project.optional-dependencies]
test = ["pytest>=8", "pytest-cov"]

[project.scripts]
example = "example.cli:main"

[tool.ruff]
line-length = 120
lint.select = ["E", "F", "I"]
lint.ignore = []

[tool.pytest.ini_options]
addopts = "-q"
testpaths = ["tests"]

[[tool.mypy.overrides]]
module = "tests.*"
disallow_untyped_defs = false
"""
PACKAGE = """[[package]]
name = "package-{0}"
version = "2.{0}.1"
source = {{ registry = "https://pypi.org/simple" }}
dependencies = [
    {{ name = "package-{1}" }},
    {{ name = "colorama", marker = "sys_platform == 'win32'" }},
]
sdist = {{ url = "https://files.example.com/{0}.tar.gz", hash = "sha256:{0:064x}", size = {0}123 }}
wheels = [
    {{ url = "https://files.example.com/{0}.whl", hash = "sha256:{1:064x}", size = {0}456 }},
]

"""
TEXTS = {
    "tiny": "[tool]\nname = 'x'\ncount = 3\n",
    "project": PROJECT,
    "lock": "version = 1\n\n" + "".join(PACKAGE.format(number, number + 1) for number in range(1, 101)),
}


@pytest.fixture(params=[original, oxiport_tomlkit], ids=["original", "port"])
def module(request):
    return request.param


@pytest.mark.parametrize("name", TEXTS)
def test_parse(benchmark, module, name):
    def parse():
        for _ in range(rounds):
            module.parse(TEXTS[name])

    rounds = 100 if name == "tiny" else 1
    benchmark(parse)


@pytest.mark.parametrize("name", ["project", "lock"])
def test_as_string(benchmark, module, name):
    benchmark(module.parse(TEXTS[name]).as_string)


def test_unwrap(benchmark, module):
    benchmark(module.parse(TEXTS["lock"]).unwrap)


@pytest.mark.parametrize("name", ["project", "lock"])
def test_dumps(benchmark, module, name):
    benchmark(module.dumps, original.parse(TEXTS[name]).unwrap())


def test_edit(benchmark, module):
    def edit():
        document = module.parse(PROJECT)
        document["project"]["version"] = "1.4.3"
        document["project"]["dependencies"].append("click")
        return module.dumps(document)

    benchmark(edit)


def test_import(benchmark, module):
    code = f"import {module.__name__} as library; library.parse('a = 1')"
    benchmark.pedantic(subprocess.run, ([sys.executable, "-c", code],), {"check": True}, rounds=10)
