"""Run the upstream tests with the port and expose the installed original."""

import sys
from pathlib import Path

import pytest

import oxiport_unidiff as port
from oxiport_unidiff import constants, errors, patch

_UPSTREAM = Path(__file__).parent / "upstream"
_MODULES = {
    "unidiff": port,
    "unidiff.__version__": port.__version__,
    "unidiff.constants": constants,
    "unidiff.errors": errors,
    "unidiff.patch": patch,
}


@pytest.hookimpl(hookwrapper=True)
def pytest_make_collect_report(collector):
    if _UPSTREAM in getattr(collector, "path", _UPSTREAM).parents:
        with pytest.MonkeyPatch.context() as monkeypatch:
            for name, module in _MODULES.items():
                monkeypatch.setitem(sys.modules, name, module)
            yield
    else:
        yield


@pytest.fixture(autouse=True)
def _upstream_modules(request, monkeypatch):
    if _UPSTREAM in request.node.path.parents:
        for name, module in _MODULES.items():
            monkeypatch.setitem(sys.modules, name, module)


@pytest.fixture(scope="session")
def original():
    """The reference library, when installed."""
    return pytest.importorskip("unidiff")
