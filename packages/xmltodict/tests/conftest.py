"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import contextlib
import sys
from collections.abc import Generator, Iterator
from pathlib import Path
from typing import Any

import pytest

import oxiport_xmltodict

UPSTREAM = Path(__file__).parent / "upstream"


@contextlib.contextmanager
def port_as_xmltodict(path: Path) -> Iterator[None]:
    """Make `import xmltodict` give the port in upstream tests."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    saved = sys.modules.pop("xmltodict", None)
    with pytest.MonkeyPatch.context() as patch:
        patch.setitem(sys.modules, "xmltodict", oxiport_xmltodict)
        yield
    if saved is not None:
        sys.modules["xmltodict"] = saved


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    for item in items:
        if item.path.parent == UPSTREAM:
            assert item.module.parse is oxiport_xmltodict.parse


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector: pytest.Collector) -> Generator[None, Any, Any]:
    with port_as_xmltodict(collector.path):
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol(item: pytest.Item) -> Generator[None, Any, Any]:
    with port_as_xmltodict(item.path):
        return (yield)
