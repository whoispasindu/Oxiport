"""Runs the original tests against the port, and gives our tests the original library."""

from __future__ import annotations

import importlib
import platform
import sys
from types import ModuleType

import pytest

import oxiport_linkify_it
from oxiport_linkify_it.main import Match

_MODULES = ("main", "tlds", "ucre")
_IS_INTEL_MAC = sys.platform == "darwin" and platform.machine() == "x86_64"


def _names() -> list[str]:
    return [name for name in sys.modules if name.partition(".")[0] == "linkify_it"]


def _aliases() -> dict[str, ModuleType]:
    parts = {f"linkify_it.{name}": importlib.import_module(f"oxiport_linkify_it.{name}") for name in _MODULES}
    return {"linkify_it": oxiport_linkify_it, **parts}


def _is_upstream(path: object) -> bool:
    return "upstream" in getattr(path, "parts", ())


def pytest_collectstart(collector: pytest.Collector) -> None:
    """The original tests import `linkify_it`, which has to be the port."""
    if _is_upstream(getattr(collector, "path", None)):
        sys.modules.update(_aliases())


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    """Python's own `re` needs more than these tests' 10 seconds on CI's Intel Macs, with the original too."""
    for item in items:
        if _IS_INTEL_MAC and item.name.startswith("test_should_not_hang_on_custom_schema_tail_scans"):
            item.add_marker(pytest.mark.timeout(60), append=False)


@pytest.fixture(autouse=True)
def _upstream_modules(request: pytest.FixtureRequest, monkeypatch: pytest.MonkeyPatch) -> None:
    if _is_upstream(request.node.path):
        for name, module in _aliases().items():
            monkeypatch.setitem(sys.modules, name, module)
        monkeypatch.setattr(Match, "__module__", "linkify_it.main")


@pytest.fixture(scope="session")
def _original_modules() -> dict[str, ModuleType]:
    others = {name: sys.modules.pop(name) for name in _names()}
    try:
        pytest.importorskip("linkify_it.main")
        for name in _MODULES:
            importlib.import_module(f"linkify_it.{name}")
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
    return _original_modules["linkify_it"]
