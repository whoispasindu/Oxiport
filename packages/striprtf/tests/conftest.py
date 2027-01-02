"""Run the upstream tests with the port and expose the installed original."""

import codecs
import sys
from pathlib import Path

import pytest

import oxiport_striprtf as port
from oxiport_striprtf import _version, striprtf

_UPSTREAM = (Path(__file__).parent / "upstream").resolve()
_SAMPLES = (_UPSTREAM / "samples").resolve()
_SAMPLE_DATA = _SAMPLES / "tests" / "rtf"
_MODULES = {
    "striprtf": port,
    "striprtf._version": _version,
    "striprtf.striprtf": striprtf,
}


def pytest_ignore_collect(collection_path):
    """Never collect the duplicate test files inside the fetched samples folder."""
    path = collection_path.resolve()
    return path == _SAMPLES or _SAMPLES in path.parents


@pytest.hookimpl(hookwrapper=True)
def pytest_make_collect_report(collector):
    """Point upstream test imports at the port and run import-time paths in the samples folder."""
    path = getattr(collector, "path", None)
    if path is not None and _UPSTREAM in path.resolve().parents:
        with pytest.MonkeyPatch.context() as monkeypatch:
            for name, module in _MODULES.items():
                monkeypatch.setitem(sys.modules, name, module)
            if _SAMPLES.is_dir():
                monkeypatch.chdir(_SAMPLES)
            yield
    else:
        yield


def _has_cp0():
    try:
        codecs.lookup("cp0")
    except LookupError:
        return False
    return True


def pytest_collection_modifyitems(items):
    """Mark upstream tests that this Python or a missing samples folder cannot pass."""
    if _has_cp0():
        for item in items:
            if item.path.name == "test_issue_46.py" and _UPSTREAM in item.path.resolve().parents:
                item.add_marker(pytest.mark.xfail(reason="this Python knows the codec cp0; the original fails too"))
    if _SAMPLE_DATA.is_dir():
        return
    reason = "upstream sample files not fetched; run python scripts/samples.py striprtf"
    skip = pytest.mark.skip(reason=reason)
    for item in items:
        if _UPSTREAM in item.path.resolve().parents and (
            hasattr(item.module, "RTF_DIR") or hasattr(item.module, "TEXT_DIR")
        ):
            item.add_marker(skip)


@pytest.fixture(autouse=True)
def _upstream_env(request, monkeypatch):
    """Keep upstream imports pointed at the port and cwd in the samples folder during tests."""
    if _UPSTREAM in request.node.path.resolve().parents:
        for name, module in _MODULES.items():
            monkeypatch.setitem(sys.modules, name, module)
        if _SAMPLES.is_dir():
            monkeypatch.chdir(_SAMPLES)


@pytest.fixture(scope="session")
def original():
    """The reference library, when installed."""
    return pytest.importorskip("striprtf.striprtf")
