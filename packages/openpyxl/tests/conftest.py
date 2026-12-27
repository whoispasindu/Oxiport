"""Runs the unmodified upstream tests against the port, and gives the other tests the original library.

The packages around the upstream test folders are empty here. Their names stand for the port, so Python must not compare
the paths of its files with them.
"""

from __future__ import annotations

import contextlib
import importlib
import os
import pkgutil
import sys
from collections.abc import Generator, Iterator
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest

import oxiport_openpyxl

UPSTREAM = Path(__file__).parent / "upstream"
MARKERS = (
    "pil_required",
    "pil_not_installed",
    "not_py33",
    "lxml_required",
    "defusedxml_required",
    "lxml_buffering",
    "no_lxml",
    "pandas_required",
    "numpy_required",
    "no_pypy",
)

os.environ["PY_IGNORE_IMPORTMISMATCH"] = "1"


def _port() -> dict[str, ModuleType]:
    modules = {"openpyxl": oxiport_openpyxl}
    for found in pkgutil.walk_packages(oxiport_openpyxl.__path__, "oxiport_openpyxl."):
        if found.name.rpartition(".")[2] not in {"_core", "_fast", "_guard", "_reading", "_writing"}:
            modules[found.name.removeprefix("oxiport_")] = importlib.import_module(found.name)
    return modules


PORT = _port()


def _names() -> list[str]:
    return [name for name in sys.modules if name.partition(".")[0] == "openpyxl"]


def _test_packages() -> dict[str, ModuleType]:
    packages = {}
    for folder in UPSTREAM.rglob("tests"):
        name = ".".join(folder.relative_to(UPSTREAM).parts)
        packages[name] = ModuleType(name)
        packages[name].__path__ = [str(folder)]
    return packages


UPSTREAM_MODULES = {**PORT, **_test_packages()}


@contextlib.contextmanager
def port_as_openpyxl(path: Path) -> Iterator[None]:
    """Make `import openpyxl` give the port in upstream tests."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    saved = {name: sys.modules.pop(name) for name in _names()}
    sys.modules.update(UPSTREAM_MODULES)
    try:
        yield
    finally:
        for name in _names():
            UPSTREAM_MODULES[name] = sys.modules.pop(name)
        sys.modules.update(saved)


class UseThePort:
    """Switches to the port while pytest loads or runs something from the upstream folder."""

    @pytest.hookimpl(wrapper=True)
    def pytest_make_collect_report(self, collector: pytest.Collector) -> Generator[None, Any, Any]:
        with port_as_openpyxl(collector.path):
            return (yield)

    @pytest.hookimpl(wrapper=True)
    def pytest_runtest_protocol(self, item: pytest.Item) -> Generator[None, Any, Any]:
        with port_as_openpyxl(item.path):
            return (yield)


def pytest_configure(config: pytest.Config) -> None:
    config.pluginmanager.register(UseThePort())
    for name in MARKERS:
        config.addinivalue_line("markers", f"{name}: used by the upstream tests")


@pytest.fixture(scope="session")
def _original_modules() -> dict[str, ModuleType]:
    others = {name: sys.modules.pop(name) for name in _names()}
    try:
        original = pytest.importorskip("openpyxl")
        for found in pkgutil.walk_packages(original.__path__, "openpyxl."):
            importlib.import_module(found.name)
        return {name: sys.modules[name] for name in _names()}
    finally:
        for name in _names():
            del sys.modules[name]
        sys.modules.update(others)


@pytest.fixture
def original(_original_modules: dict[str, ModuleType], monkeypatch: pytest.MonkeyPatch) -> ModuleType:
    """The original library, which finds its own modules as long as the test runs."""
    for name, module in _original_modules.items():
        monkeypatch.setitem(sys.modules, name, module)
    return _original_modules["openpyxl"]


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    """Expect the failures that the original has too: this test gives lxml a file where it wants text."""
    for item in items:
        if item.name.startswith("test_iterparse[") and item.path.parent.parent.name == "xml":
            item.add_marker(pytest.mark.xfail(raises=TypeError, reason="fails with the original too"))
