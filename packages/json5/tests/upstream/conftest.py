"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import contextlib
import importlib
import importlib.util
import os
import pkgutil
import sys
from collections.abc import Generator, Iterator
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest

import oxiport_json5

HERE = Path(__file__).parent


def load_tests_package() -> dict[str, ModuleType]:
    """Load `tests.host_fake`, which the upstream tests import by that name."""
    spec = importlib.util.spec_from_file_location("tests.host_fake", HERE / "host_fake.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return {"tests": ModuleType("tests"), "tests.host_fake": module}


PORT = {"json5": oxiport_json5, **load_tests_package()}
for submodule in pkgutil.iter_modules(oxiport_json5.__path__):
    if submodule.name != "__main__":
        PORT[f"json5.{submodule.name}"] = importlib.import_module(f"oxiport_json5.{submodule.name}")


@contextlib.contextmanager
def port_as_json5() -> Iterator[None]:
    """Make `import json5` give the port, also in the processes that the tests start."""
    saved = {name: module for name, module in sys.modules.items() if name.partition(".")[0] in ("json5", "tests")}
    for name in saved:
        del sys.modules[name]
    sys.modules.update(PORT)
    with pytest.MonkeyPatch.context() as patch:
        patch.setenv("PYTHONPATH", str(HERE.parent / "bin"), prepend=os.pathsep)
        try:
            yield
        finally:
            for name in PORT:
                sys.modules.pop(name, None)
            sys.modules.update(saved)


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    for item in items:
        module = getattr(item, "module", None)
        if item.path.parent == HERE and hasattr(module, "json5"):
            assert module.json5 is oxiport_json5


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report() -> Generator[None, Any, Any]:
    with port_as_json5():
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol() -> Generator[None, Any, Any]:
    with port_as_json5():
        return (yield)
