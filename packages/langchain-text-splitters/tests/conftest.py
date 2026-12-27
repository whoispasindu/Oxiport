"""Runs the original tests against the port, and gives our tests the original library."""

from __future__ import annotations

import importlib
import os
import sys
from pathlib import Path
from types import ModuleType

import pytest

_HERE = Path(__file__).parent
_UPSTREAM = _HERE / "upstream"
_NAME = "langchain_text_splitters"
_MODULES = (
    "base",
    "character",
    "html",
    "json",
    "jsx",
    "konlpy",
    "latex",
    "markdown",
    "nltk",
    "python",
    "sentence_transformers",
    "spacy",
)
_paths = [str(_HERE / "names"), os.environ.get("PYTHONPATH")]
os.environ["PYTHONPATH"] = os.pathsep.join(path for path in _paths if path)


def _port() -> dict[str, ModuleType]:
    parts = {f"{_NAME}.{name}": importlib.import_module(f"oxiport_{_NAME}.{name}") for name in _MODULES}
    return {_NAME: importlib.import_module(f"oxiport_{_NAME}"), **parts}


def _names() -> list[str]:
    return [name for name in sys.modules if name.partition(".")[0] == _NAME]


def pytest_configure(config: pytest.Config) -> None:
    """The original `conftest.py` is found too late for its own options."""
    config.option.only_extended = False
    config.option.only_core = False
    config.addinivalue_line("markers", "requires(*packages): packages that the test needs")


def pytest_collectstart(collector: pytest.Collector) -> None:
    """The original tests import `langchain_text_splitters`, which has to be the port."""
    if _UPSTREAM in getattr(collector, "path", _HERE).parents:
        sys.modules.update(_port())


@pytest.fixture(autouse=True)
def _upstream_modules(request: pytest.FixtureRequest, monkeypatch: pytest.MonkeyPatch) -> None:
    if _UPSTREAM in request.node.path.parents:
        for name, module in _port().items():
            monkeypatch.setitem(sys.modules, name, module)


@pytest.fixture(scope="session")
def original() -> ModuleType:
    """The original library."""
    others = {name: sys.modules.pop(name) for name in _names()}
    try:
        module = pytest.importorskip(_NAME)
        for name in _MODULES:
            importlib.import_module(f"{_NAME}.{name}")
        return module
    finally:
        for name in _names():
            del sys.modules[name]
        sys.modules.update(others)
