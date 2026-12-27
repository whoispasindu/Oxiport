"""Runs the unmodified upstream tests against the port, and gives our tests the original library."""

from __future__ import annotations

import contextlib
import importlib
import sys
from collections.abc import Generator, Iterator
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest

import oxiport_prettytable
import oxiport_prettytable._version
import oxiport_prettytable.colortable
import oxiport_prettytable.prettytable
from oxiport_prettytable import _fast

UPSTREAM = Path(__file__).parent / "upstream"
PORT: dict[str, ModuleType] = {
    "prettytable": oxiport_prettytable,
    "prettytable._version": oxiport_prettytable._version,
    "prettytable.prettytable": oxiport_prettytable.prettytable,
    "prettytable.colortable": oxiport_prettytable.colortable,
}


def _names() -> list[str]:
    return [name for name in sys.modules if name.partition(".")[0] == "prettytable"]


@contextlib.contextmanager
def port_as_prettytable(path: Path) -> Iterator[None]:
    """Make `import prettytable` give the port in upstream tests."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    saved = {name: sys.modules.pop(name) for name in _names()}
    sys.modules.update(PORT)
    upstream_str = str(UPSTREAM)
    added_path = upstream_str not in sys.path
    if added_path:
        sys.path.insert(0, upstream_str)
    try:
        yield
    finally:
        if added_path and upstream_str in sys.path:
            sys.path.remove(upstream_str)
        for name in _names():
            sys.modules.pop(name, None)
        sys.modules.update(saved)


class UseThePort:
    """Switches to the port while pytest collects or runs upstream tests."""

    @pytest.hookimpl(wrapper=True)
    def pytest_make_collect_report(self, collector: pytest.Collector) -> Generator[None, Any, Any]:
        with port_as_prettytable(collector.path):
            return (yield)

    @pytest.hookimpl(wrapper=True)
    def pytest_runtest_protocol(self, item: pytest.Item) -> Generator[None, Any, Any]:
        with port_as_prettytable(item.path):
            return (yield)


_startup = port_as_prettytable(UPSTREAM)
_startup.__enter__()


def pytest_configure(config: pytest.Config) -> None:
    """End the switch that lets pytest load the upstream conftest.py before it collects."""
    _startup.__exit__(None, None, None)
    config.pluginmanager.register(UseThePort())


@pytest.fixture(scope="session")
def _original_modules() -> dict[str, ModuleType]:
    others = {name: sys.modules.pop(name) for name in _names()}
    try:
        pytest.importorskip("prettytable")
        for sub in ("_version", "prettytable", "colortable"):
            importlib.import_module(f"prettytable.{sub}")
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
    return _original_modules["prettytable"]


@pytest.fixture
def fast_calls(monkeypatch: pytest.MonkeyPatch) -> list[tuple[str, bool]]:
    """Records acceptance of the actual Python hooks."""
    calls = []
    library = _fast.library

    class Recorder:
        def __getattr__(self, name):
            run = getattr(library, name)

            def record(*args):
                result = run(*args)
                calls.append((name, result is not None))
                return result

            return record

    monkeypatch.setattr(_fast, "library", Recorder())
    return calls
