"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import contextlib
import sys
from typing import TYPE_CHECKING

import pytest

import oxiport_pyspellchecker

if TYPE_CHECKING:
    from collections.abc import Iterator


@contextlib.contextmanager
def _port_as_spellchecker() -> Iterator[None]:
    saved = {name: module for name, module in sys.modules.items() if name.split(".")[0] == "spellchecker"}
    for name in saved:
        del sys.modules[name]
    sys.modules["spellchecker"] = oxiport_pyspellchecker
    try:
        yield
    finally:
        del sys.modules["spellchecker"]
        sys.modules.update(saved)


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector):
    with _port_as_spellchecker():
        report = yield
    if isinstance(collector, pytest.Module) and collector.path.name == "spellchecker_test.py":
        assert collector.obj.SpellChecker is oxiport_pyspellchecker.SpellChecker
    return report
