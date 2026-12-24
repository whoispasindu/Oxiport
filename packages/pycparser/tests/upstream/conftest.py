"""Runs the original tests against oxiport_pycparser."""

import importlib
import os
import sys
from pathlib import Path

import pytest

import oxiport_pycparser

HERE = Path(__file__).parent

sys.modules["pycparser"] = oxiport_pycparser
for _name in ("ast_transforms", "c_ast", "c_generator", "c_lexer", "c_parser"):
    sys.modules[f"pycparser.{_name}"] = importlib.import_module(f"oxiport_pycparser.{_name}")


@pytest.fixture(autouse=True)
def _in_the_original_folder(monkeypatch):
    """Some tests need files by their relative path, and some start programs that import `pycparser`."""
    monkeypatch.chdir(HERE)
    paths = [str(HERE.parent / "alias"), os.environ.get("PYTHONPATH", "")]
    monkeypatch.setenv("PYTHONPATH", os.pathsep.join(filter(None, paths)))
