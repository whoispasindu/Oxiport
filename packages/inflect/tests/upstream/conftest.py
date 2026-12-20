"""Route upstream inflect tests to oxiport_inflect."""

from __future__ import annotations

import contextlib
import sys
from collections.abc import Generator, Iterator
from typing import Any

import pytest

import oxiport_inflect


@contextlib.contextmanager
def _use_oxiport() -> Iterator[None]:
    previous = sys.modules.get("inflect")
    sys.modules["inflect"] = oxiport_inflect
    try:
        yield
    finally:
        if previous is None:
            sys.modules.pop("inflect", None)
        else:
            sys.modules["inflect"] = previous


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    if sys.version_info < (3, 10):
        reason = "typing.get_type_hints cannot read X | Y annotations before Python 3.10, which inflect needs"
        for item in items:
            if item.name == "test_word_annotation_keeps_runtime_validation":
                item.add_marker(pytest.mark.skip(reason=reason))


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report() -> Generator[None, Any, Any]:
    with _use_oxiport():
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol() -> Generator[None, Any, Any]:
    with _use_oxiport():
        return (yield)
