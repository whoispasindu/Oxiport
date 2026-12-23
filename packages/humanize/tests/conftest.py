"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import contextlib
import sys
from collections.abc import Generator, Iterator
from pathlib import Path
from typing import Any

import pytest

import oxiport_humanize

UPSTREAM = Path(__file__).parent / "upstream"


@contextlib.contextmanager
def port_as_humanize(path: Path) -> Iterator[None]:
    """Make `import humanize` give the port in upstream tests."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    original = {name: module for name, module in sys.modules.items() if name.split(".")[0] == "humanize"}
    port = {name: module for name, module in sys.modules.items() if name.split(".")[0] == "oxiport_humanize"}
    for name in original:
        del sys.modules[name]
    renamed = {name.removeprefix("oxiport_"): module for name, module in port.items()}
    sys.modules.update(renamed)
    try:
        yield
    finally:
        for name in renamed:
            del sys.modules[name]
        sys.modules.update(original)


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    for item in items:
        module = getattr(item, "module", None)
        if item.path.parent == UPSTREAM and hasattr(module, "humanize"):
            assert module.humanize is oxiport_humanize
        if getattr(item, "originalname", None) == "test_update_translations":
            item.add_marker(pytest.mark.skip(reason="tests a script that is only in humanize's own repository"))


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector: pytest.Collector) -> Generator[None, Any, Any]:
    with port_as_humanize(collector.path):
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol(item: pytest.Item) -> Generator[None, Any, Any]:
    with port_as_humanize(item.path):
        return (yield)
