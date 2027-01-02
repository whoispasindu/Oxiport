"""Run the upstream tests with the port and expose the installed original."""

import os
import sys
from pathlib import Path

import pytest

import oxiport_python_multipart as port
from oxiport_python_multipart import _version, decoders, exceptions, multipart

_UPSTREAM = Path(__file__).parent / "upstream"
_MODULES = {
    "python_multipart": port,
    "python_multipart._version": _version,
    "python_multipart.decoders": decoders,
    "python_multipart.exceptions": exceptions,
    "python_multipart.multipart": multipart,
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


def pytest_pycollect_makeitem(collector, name, obj):
    """Shorten test names that Windows cannot hold in an environment variable."""
    if isinstance(obj, type):
        for index, long_name in enumerate([key for key in vars(obj) if len(key) > 10_000]):
            setattr(obj, f"{long_name[:200]}_{index}", vars(obj)[long_name])
            delattr(obj, long_name)


def _reads_any_file_name():
    try:
        os.path.basename(b"\xa9")
    except UnicodeDecodeError:
        return False
    return True


def pytest_collection_modifyitems(items):
    """Expect the failure that the original has too, on Windows with Python 3.15."""
    if not _reads_any_file_name():
        for item in items:
            if item.name == "test_request_body_fuzz":
                item.add_marker(pytest.mark.xfail(reason="Python cannot split a random file name", strict=False))


@pytest.fixture(autouse=True)
def _upstream_modules(request, monkeypatch):
    if _UPSTREAM in request.node.path.parents:
        for name, module in _MODULES.items():
            monkeypatch.setitem(sys.modules, name, module)


@pytest.fixture(scope="session")
def original():
    """The reference library, when installed."""
    return pytest.importorskip("python_multipart")
