"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import contextlib
import importlib
import importlib.util
import pkgutil
import sys
from collections.abc import Generator, Iterator
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest

import oxiport_pygments

UPSTREAM = Path(__file__).parent / "upstream"

# Needs a package only to check the colors of the styles, which are the original ones.
collect_ignore = ["upstream/contrast"]

PORT = {"pygments": oxiport_pygments}
for submodule in pkgutil.walk_packages(oxiport_pygments.__path__, "oxiport_pygments."):
    if submodule.name.rpartition(".")[2] not in {"__main__", "sphinxext"}:
        PORT[submodule.name.removeprefix("oxiport_")] = importlib.import_module(submodule.name)


@contextlib.contextmanager
def port_as_pygments(path: Path) -> Iterator[None]:
    """Make `import pygments` give the port in upstream tests, and `import tests` give their folder."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    is_replaced = {"pygments", "tests"}.__contains__
    saved = {name: module for name, module in sys.modules.items() if is_replaced(name.partition(".")[0])}
    for name in saved:
        del sys.modules[name]
    sys.modules.update(PORT)
    try:
        yield
    finally:
        for name in [name for name in sys.modules if is_replaced(name.partition(".")[0])]:
            del sys.modules[name]
        sys.modules.update(saved)


def load_upstream_conftest() -> ModuleType:
    """The classes that compare the tokens of the sample files, using the port."""
    spec = importlib.util.spec_from_file_location("tests.conftest", UPSTREAM / "conftest.py")
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    with port_as_pygments(UPSTREAM):
        spec.loader.exec_module(module)
    assert module.pygments is oxiport_pygments
    return module


TESTS = ModuleType("tests")
TESTS.__path__ = [str(UPSTREAM)]
PORT.update({"tests": TESTS, "tests.conftest": load_upstream_conftest()})


class UseThePort:
    """Switches to the port while pytest loads or runs something from the upstream folder."""

    @pytest.hookimpl(wrapper=True)
    def pytest_make_collect_report(self, collector: pytest.Collector) -> Generator[None, Any, Any]:
        with port_as_pygments(collector.path):
            return (yield)

    @pytest.hookimpl(wrapper=True)
    def pytest_runtest_protocol(self, item: pytest.Item) -> Generator[None, Any, Any]:
        with port_as_pygments(item.path):
            return (yield)


def pytest_configure(config: pytest.Config) -> None:
    config.pluginmanager.register(UseThePort())
    if not hasattr(config.option, "update_goldens"):
        for name in ("--update-goldens", "update_goldens"):
            setattr(config.option, name, False)


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    for item in items:
        module = getattr(item, "module", None)
        if item.path.parent == UPSTREAM and hasattr(module, "pygments"):
            assert module.pygments is oxiport_pygments
