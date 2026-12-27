"""Runs the original tests against the port, and gives our tests the original library."""

from __future__ import annotations

import doctest
import os
import sys
from pathlib import Path
from types import ModuleType

import pytest

import oxiport_jsonpatch
from oxiport_jsonpatch import cli

_HERE = Path(__file__).parent
_UPSTREAM = _HERE / "upstream"
_PORT = {"jsonpatch": oxiport_jsonpatch, "jsonpatch_cli": cli}
_paths = [str(_HERE / "names"), os.environ.get("PYTHONPATH")]
os.environ["PYTHONPATH"] = os.pathsep.join(path for path in _paths if path)


class _Checker(doctest.OutputChecker):
    """Tracebacks in the documentation have the name of the original library."""

    def check_output(self, want: str, got: str, optionflags: int) -> bool:
        return super().check_output(want, got.replace("oxiport_jsonpatch.", "jsonpatch."), optionflags)


def pytest_collect_file(file_path: Path, parent: pytest.Collector) -> pytest.Module | None:
    """The original test files have names that pytest does not look for."""
    if file_path.parent == _UPSTREAM and file_path.name in ("tests.py", "property_tests.py"):
        return pytest.Module.from_parent(parent, path=file_path)
    return None


def pytest_collectstart(collector: pytest.Collector) -> None:
    """The original tests import `jsonpatch`, which has to be the port."""
    if _UPSTREAM in getattr(collector, "path", _HERE).parents:
        sys.modules.update(_PORT)


@pytest.fixture(autouse=True)
def _upstream_modules(request: pytest.FixtureRequest, monkeypatch: pytest.MonkeyPatch) -> None:
    if _UPSTREAM in request.node.path.parents:
        for name, module in _PORT.items():
            monkeypatch.setitem(sys.modules, name, module)
        monkeypatch.setattr(doctest, "OutputChecker", _Checker)


@pytest.fixture(scope="session")
def original() -> ModuleType:
    """The original library."""
    others = {name: sys.modules.pop(name) for name in _PORT if name in sys.modules}
    try:
        return pytest.importorskip("jsonpatch")
    finally:
        sys.modules.pop("jsonpatch", None)
        sys.modules.update(others)
