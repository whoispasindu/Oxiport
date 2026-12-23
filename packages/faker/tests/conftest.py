"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import contextlib
import sys
from collections.abc import Generator, Iterator, Sequence
from importlib import import_module
from importlib.abc import Loader, MetaPathFinder
from importlib.machinery import ModuleSpec
from importlib.util import spec_from_loader
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest

import oxiport_faker
from oxiport_faker.contrib.pytest import plugin

UPSTREAM = Path(__file__).parent / "upstream"

# Fixtures of a conftest win over those of a plugin. With both libraries installed, the plugin loaded last would win.
faker = plugin.faker
_session_faker = plugin._session_faker


def is_faker(name: str) -> bool:
    return name == "faker" or name.startswith("faker.")


class PortAsFaker(MetaPathFinder, Loader):
    """Gives the port's own module object for every import of a Faker module."""

    def __init__(self) -> None:
        self.specs: dict[str, ModuleSpec | None] = {}

    def find_spec(self, name: str, path: Sequence[str] | None, target: ModuleType | None = None) -> ModuleSpec | None:
        if name == "tests":
            spec = ModuleSpec(name, None, is_package=True)
            spec.submodule_search_locations = [str(UPSTREAM)]
            return spec
        return spec_from_loader(name, self) if is_faker(name) else None

    def create_module(self, spec: ModuleSpec) -> ModuleType:
        module = import_module("oxiport_" + spec.name)
        self.specs[module.__name__] = module.__spec__
        return module

    def exec_module(self, module: ModuleType) -> None:
        module.__spec__ = self.specs.pop(module.__name__)


@contextlib.contextmanager
def port_as_faker(path: Path) -> Iterator[None]:
    """Make `import faker` give the port in upstream tests."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    original = {name: module for name, module in sys.modules.items() if is_faker(name)}
    for name in original:
        del sys.modules[name]
    finder = PortAsFaker()
    sys.meta_path.insert(0, finder)
    sys.modules.update(
        {
            name.removeprefix("oxiport_"): module
            for name, module in list(sys.modules.items())
            if name.startswith("oxiport_") and is_faker(name.removeprefix("oxiport_"))
        }
    )
    try:
        yield
    finally:
        sys.meta_path.remove(finder)
        for name in [name for name in sys.modules if is_faker(name)]:
            del sys.modules[name]
        sys.modules.update(original)


@pytest.fixture(autouse=True)
def no_original_plugin(request: pytest.FixtureRequest, monkeypatch: pytest.MonkeyPatch) -> None:
    """Keep the original's plugin out of the pytest runs that an upstream test starts."""
    if request.path.is_relative_to(UPSTREAM) and "testdir" in request.fixturenames:
        request.getfixturevalue("testdir")
        monkeypatch.setenv("PYTEST_ADDOPTS", "-p no:faker")


def pytest_addoption(parser: pytest.Parser, pluginmanager: pytest.PytestPluginManager) -> None:
    """Load the upstream conftest files early: pytest accepts what they declare only at start-up."""
    for conftest in sorted(UPSTREAM.rglob("conftest.py")):
        with port_as_faker(conftest):
            pluginmanager._loadconftestmodules(
                conftest.parent, "importlib", UPSTREAM.parents[3], consider_namespace_packages=False
            )


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    for item in items:
        module = getattr(item, "module", None)
        if item.path.is_relative_to(UPSTREAM) and hasattr(module, "Faker"):
            assert module.Faker is oxiport_faker.Faker


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector: pytest.Collector) -> Generator[None, Any, Any]:
    with port_as_faker(collector.path):
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol(item: pytest.Item) -> Generator[None, Any, Any]:
    with port_as_faker(item.path):
        return (yield)
