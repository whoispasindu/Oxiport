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


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report() -> Generator[None, Any, Any]:
    with _use_oxiport():
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol() -> Generator[None, Any, Any]:
    with _use_oxiport():
        return (yield)
