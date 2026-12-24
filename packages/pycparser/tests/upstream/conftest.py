"""Runs the original tests against oxiport_pycparser."""

import importlib
import os
import shutil
import sys
from pathlib import Path

import pytest

import oxiport_pycparser

HERE = Path(__file__).parent
NEED_A_PREPROCESSOR = {
    "test_all_examples",
    "test_c11_with_cpp",
    "test_no_real_content_after_cpp",
    "test_to_type_with_cpp",
    "test_va_arg_preserves_type",
    "test_with_cpp",
}

sys.modules["pycparser"] = oxiport_pycparser
for _name in ("ast_transforms", "c_ast", "c_generator", "c_lexer", "c_parser"):
    sys.modules[f"pycparser.{_name}"] = importlib.import_module(f"oxiport_pycparser.{_name}")


def pytest_collection_modifyitems(items):
    """The original tests expect `cpp` and `gcc` on everything but Windows, but Alpine Linux does not have them."""
    if shutil.which("cpp") and shutil.which("gcc"):
        return
    for item in items:
        if item.name in NEED_A_PREPROCESSOR:
            item.add_marker(pytest.mark.skip(reason="needs a C preprocessor"))


@pytest.fixture(autouse=True)
def _in_the_original_folder(monkeypatch):
    """Some tests need files by their relative path, and some start programs that import `pycparser`."""
    monkeypatch.chdir(HERE)
    paths = [str(HERE.parent / "alias"), os.environ.get("PYTHONPATH", "")]
    monkeypatch.setenv("PYTHONPATH", os.pathsep.join(filter(None, paths)))
