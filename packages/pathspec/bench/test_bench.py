"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import pathlib
import subprocess
import sys

import pytest

import oxiport_pathspec

pytest.importorskip("pathspec.gitignore")
import pathspec as original  # noqa: E402

LINES = """# Byte-compiled
__pycache__/
*.py[cod]
*.so
# Packaging
/build/
dist/
*.egg-info/
.eggs/
# Tests
.pytest_cache/
.coverage
.coverage.*
htmlcov/
.tox/
# Environments
.env
.venv
venv/
# Editors
.idea/
.vscode/*
!.vscode/settings.json
*.swp
.DS_Store
# Others
node_modules/
docs/**/*.html
*.log
/tmp*
""".splitlines()
FILES = [
    f"src/package{number % 50}/module{number % 7}/file{number}.{'pyc' if number % 10 == 0 else 'py'}"
    for number in range(5000)
]


@pytest.fixture(params=[original, oxiport_pathspec], ids=["original", "port"])
def module(request):
    return request.param


def often(work, *arguments):
    """Calls short work many times, because clocks are too coarse for one call."""

    def repeat():
        for _ in range(1000):
            work(*arguments)

    return repeat


def test_git_match_files(benchmark, module):
    spec = module.GitIgnoreSpec.from_lines(LINES)
    benchmark(lambda: list(spec.match_files(FILES)))


def test_match_files(benchmark, module):
    spec = module.PathSpec.from_lines("gitignore", LINES)
    benchmark(lambda: list(spec.match_files(FILES)))


def test_check_files(benchmark, module):
    spec = module.GitIgnoreSpec.from_lines(LINES)
    benchmark(lambda: list(spec.check_files(FILES)))


def test_paths(benchmark, module):
    spec = module.GitIgnoreSpec.from_lines(LINES)
    paths = [pathlib.Path(file) for file in FILES]
    benchmark(lambda: list(spec.match_files(paths)))


def test_match_file(benchmark, module):
    spec = module.GitIgnoreSpec.from_lines(LINES)
    benchmark(often(spec.match_file, "src/package/module/file.py"))


def test_one_pattern(benchmark, module):
    spec = module.PathSpec.from_lines("gitignore", ["*.txt"])
    benchmark(often(spec.match_file, "src/package/module/file.py"))


def test_from_lines(benchmark, module):
    benchmark(module.GitIgnoreSpec.from_lines, LINES)


def test_match_tree(benchmark, module, tmp_path):
    for number in range(20):
        folder = tmp_path / f"folder{number}"
        folder.mkdir()
        for other in range(20):
            (folder / f"file{other}.{'pyc' if other % 5 == 0 else 'py'}").touch()
    spec = module.GitIgnoreSpec.from_lines(LINES)
    benchmark(lambda: list(spec.match_tree_files(tmp_path)))


def test_import(benchmark, module):
    code = f"import {module.__name__} as library; library.GitIgnoreSpec.from_lines(['*.pyc']).match_file('a.py')"
    benchmark.pedantic(subprocess.run, ([sys.executable, "-c", code],), {"check": True}, rounds=10)
