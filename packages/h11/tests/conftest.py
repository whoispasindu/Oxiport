"""Run the upstream suite against the port and keep the optional reference library apart."""

import sys
from pathlib import Path

import pytest

import oxiport_h11 as port

_UPSTREAM = Path(__file__).parent / "upstream"
sys.path.insert(0, str(_UPSTREAM))


@pytest.hookimpl(hookwrapper=True)
def pytest_make_collect_report(collector):
    if _UPSTREAM in getattr(collector, "path", _UPSTREAM).parents:
        with pytest.MonkeyPatch.context() as monkeypatch:
            monkeypatch.setitem(sys.modules, "h11", port)
            yield
    else:
        yield


@pytest.fixture(scope="session")
def original():
    return pytest.importorskip("h11")
