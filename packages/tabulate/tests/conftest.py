"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import contextlib
import sys
from collections.abc import Generator, Iterator
from pathlib import Path
from typing import Any

import pytest

import oxiport_tabulate

HERE = Path(__file__).parent
UPSTREAM = HERE / "upstream"


@contextlib.contextmanager
def port_as_tabulate(path: Path) -> Iterator[None]:
    """Make `import tabulate` give the port in upstream tests, and `tabulate/__init__.py` run it as a script."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    saved = {name: sys.modules.pop(name) for name in ("tabulate", "common") if name in sys.modules}
    with pytest.MonkeyPatch.context() as patch:
        patch.setitem(sys.modules, "tabulate", oxiport_tabulate)
        patch.syspath_prepend(UPSTREAM)
        patch.chdir(HERE / "bin")
        try:
            yield
        finally:
            sys.modules.pop("common", None)
    sys.modules.update(saved)


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    for item in items:
        module = getattr(item, "module", None)
        if item.path.parent == UPSTREAM and hasattr(module, "tabulate"):
            assert module.tabulate in (oxiport_tabulate, oxiport_tabulate.tabulate)


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector: pytest.Collector) -> Generator[None, Any, Any]:
    with port_as_tabulate(collector.path):
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol(item: pytest.Item) -> Generator[None, Any, Any]:
    with port_as_tabulate(item.path):
        return (yield)
