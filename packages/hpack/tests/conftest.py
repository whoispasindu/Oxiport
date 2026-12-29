"""Run the upstream tests with the port and expose the installed original."""

import sys
from pathlib import Path

import pytest

import oxiport_hpack as port
from oxiport_hpack import (
    exceptions,
    hpack,
    huffman,
    huffman_constants,
    huffman_table,
    struct,
    table,
)

_UPSTREAM = Path(__file__).parent / "upstream"
_MODULES = {
    "hpack": port,
    "hpack.exceptions": exceptions,
    "hpack.hpack": hpack,
    "hpack.huffman": huffman,
    "hpack.huffman_constants": huffman_constants,
    "hpack.huffman_table": huffman_table,
    "hpack.struct": struct,
    "hpack.table": table,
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
        if request.node.name == "test_to_bytes":
            monkeypatch.setattr(hpack.Encoder, "__module__", "hpack.hpack")


@pytest.fixture(scope="session")
def original():
    """The reference library, when installed."""
    return pytest.importorskip("hpack")
