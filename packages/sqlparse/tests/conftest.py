"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import contextlib
import importlib
import os
import pkgutil
import sys
from collections.abc import Generator, Iterator
from pathlib import Path
from typing import Any

import pytest

import oxiport_sqlparse

HERE = Path(__file__).parent
UPSTREAM = HERE / "upstream"

PORT = {"sqlparse": oxiport_sqlparse}
for submodule in pkgutil.walk_packages(oxiport_sqlparse.__path__, "oxiport_sqlparse."):
    if not submodule.name.endswith("__main__"):
        PORT[submodule.name.removeprefix("oxiport_")] = importlib.import_module(submodule.name)


@contextlib.contextmanager
def port_as_sqlparse(path: Path) -> Iterator[None]:
    """Make `import sqlparse` give the port in upstream tests and in the processes that they start."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    saved = {name: module for name, module in sys.modules.items() if name.partition(".")[0] == "sqlparse"}
    for name in saved:
        del sys.modules[name]
    sys.modules.update(PORT)
    with pytest.MonkeyPatch.context() as patch:
        patch.setenv("PYTHONPATH", str(HERE / "bin"), prepend=os.pathsep)
        try:
            yield
        finally:
            for name in PORT:
                sys.modules.pop(name, None)
            sys.modules.update(saved)


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    for item in items:
        module = getattr(item, "module", None)
        if item.path.parent == UPSTREAM and hasattr(module, "sqlparse"):
            assert module.sqlparse is oxiport_sqlparse


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector: pytest.Collector) -> Generator[None, Any, Any]:
    with port_as_sqlparse(collector.path):
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol(item: pytest.Item) -> Generator[None, Any, Any]:
    with port_as_sqlparse(item.path):
        return (yield)
