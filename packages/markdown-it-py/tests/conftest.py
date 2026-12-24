"""Lets the original tests run against the port, and gives our tests the original library."""

from __future__ import annotations

import importlib
import pkgutil
import sys
import time
from pathlib import Path
from types import ModuleType

import pytest

import oxiport_markdown_it

_UPSTREAM = Path(__file__).parent / "upstream"
# It builds the source package of the original, which is not part of the port.
collect_ignore = ["upstream/test_packaging"]


def _names() -> list[str]:
    return [name for name in sys.modules if name.partition(".")[0] == "markdown_it"]


def _port_modules() -> dict[str, ModuleType]:
    """The modules of the port under the names of the original."""
    found = {"markdown_it": oxiport_markdown_it}
    for module in pkgutil.walk_packages(oxiport_markdown_it.__path__, "oxiport_markdown_it."):
        found[module.name[8:]] = importlib.import_module(module.name)
    return found


_PORT = _port_modules()


def pytest_collectstart(collector: pytest.Collector) -> None:
    """The original tests import ``markdown_it``. Give them the port."""
    path = getattr(collector, "path", None)
    if path is not None and _UPSTREAM in [path, *path.parents]:
        sys.modules.update(_PORT)


@pytest.fixture(autouse=True)
def _port_for_original_tests(request: pytest.FixtureRequest, monkeypatch: pytest.MonkeyPatch) -> None:
    if _UPSTREAM in request.path.parents:
        for name, module in _PORT.items():
            monkeypatch.setitem(sys.modules, name, module)


@pytest.fixture(autouse=True)
def _exact_clock(request: pytest.FixtureRequest, monkeypatch: pytest.MonkeyPatch) -> None:
    """Windows counts processor time in steps of 15 ms, so some runs of the original tests take none."""
    if sys.platform == "win32" and _UPSTREAM in request.path.parents:
        monkeypatch.setattr(time, "process_time", time.perf_counter)


@pytest.fixture(scope="session")
def _original_modules() -> dict[str, ModuleType]:
    others = {name: sys.modules.pop(name) for name in _names()}
    try:
        original = pytest.importorskip("markdown_it")
        for found in pkgutil.walk_packages(original.__path__, "markdown_it."):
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
    return _original_modules["markdown_it"]
