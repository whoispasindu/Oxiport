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

import oxiport_phonenumbers

UPSTREAM = Path(__file__).parent / "upstream"

os.environ.setdefault("PROTOCOL_BUFFERS_PYTHON_IMPLEMENTATION", "python")

PORT = {"phonenumbers": oxiport_phonenumbers}
for submodule in pkgutil.walk_packages(oxiport_phonenumbers.__path__, "oxiport_phonenumbers."):
    if "data." in submodule.name:
        continue
    PORT[submodule.name.removeprefix("oxiport_")] = importlib.import_module(submodule.name)


@contextlib.contextmanager
def port_as_phonenumbers(path: Path) -> Iterator[None]:
    """Make `import phonenumbers` give the port in upstream tests."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    saved = {name: module for name, module in sys.modules.items() if name.partition(".")[0] == "phonenumbers"}
    for name in saved:
        del sys.modules[name]
    sys.modules.update(PORT)
    try:
        yield
    finally:
        for name in PORT:
            sys.modules.pop(name, None)
        sys.modules.update(saved)


def pytest_collect_file(file_path: Path, parent: pytest.Collector) -> pytest.Collector | None:
    if file_path.is_relative_to(UPSTREAM) and file_path.name.endswith("test.py"):
        return pytest.Module.from_parent(parent, path=file_path)
    return None


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector: pytest.Collector) -> Generator[None, Any, Any]:
    with port_as_phonenumbers(collector.path):
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol(item: pytest.Item) -> Generator[None, Any, Any]:
    with port_as_phonenumbers(item.path):
        return (yield)
