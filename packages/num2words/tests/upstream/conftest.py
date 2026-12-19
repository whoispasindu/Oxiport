"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import contextlib
import importlib
import pkgutil
import sys
from typing import TYPE_CHECKING

import pytest

import oxiport_num2words

if TYPE_CHECKING:
    from collections.abc import Iterator

PORT = {"num2words": oxiport_num2words}
for submodule in pkgutil.iter_modules(oxiport_num2words.__path__):
    if submodule.name != "cli":
        PORT[f"num2words.{submodule.name}"] = importlib.import_module(f"oxiport_num2words.{submodule.name}")


@contextlib.contextmanager
def _port_as_num2words() -> Iterator[None]:
    saved = {name: module for name, module in sys.modules.items() if name.split(".")[0] == "num2words"}
    for name in saved:
        del sys.modules[name]
    sys.modules.update(PORT)
    try:
        yield
    finally:
        for name in PORT:
            del sys.modules[name]
        sys.modules.update(saved)


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector):
    with _port_as_num2words():
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_call(item):
    with _port_as_num2words():
        return (yield)


def pytest_collection_modifyitems(items):
    for item in items:
        function = getattr(getattr(item, "module", None), "num2words", None)
        if callable(function) and item.path.parent.name == "upstream":
            assert function is oxiport_num2words.num2words
