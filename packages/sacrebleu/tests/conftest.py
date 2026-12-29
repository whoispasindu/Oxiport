"""Run the upstream tests with the port and expose the installed original."""

import importlib
import os
import shutil
import sys
import tempfile
from contextlib import contextmanager
from pathlib import Path

import pytest

import oxiport_sacrebleu as port

_UPSTREAM = (Path(__file__).parent / "upstream").resolve()
_SIGNIFICANCE = _UPSTREAM / "test_significance.py"
_DOWNLOADS = ("test_api_get_source", "test_api_get_reference")
_SAMPLE = _UPSTREAM / "samples" / "wmt17_en_de_systems.pkl.bz2"

collect_ignore = ["upstream/test_dataset.py"]
if not _SAMPLE.exists():
    collect_ignore.append("upstream/test_significance.py")

importlib.import_module("oxiport_sacrebleu.significance")


def _aliases():
    mapping = {"sacrebleu": port}
    prefix = "oxiport_sacrebleu."
    for name, module in list(sys.modules.items()):
        if name.startswith(prefix):
            mapping["sacrebleu." + name[len(prefix) :]] = module
    return mapping


def _in_upstream(path):
    return path is not None and _UPSTREAM in path.resolve().parents


@contextmanager
def _sample_in_place():
    """Offer the sample at the path that the upstream test opens while it is imported."""
    with tempfile.TemporaryDirectory() as folder, pytest.MonkeyPatch.context() as monkeypatch:
        target = Path(folder) / "test" / _SAMPLE.name
        target.parent.mkdir()
        shutil.copyfile(_SAMPLE, target)
        monkeypatch.chdir(folder)
        yield


@pytest.hookimpl(hookwrapper=True)
def pytest_make_collect_report(collector):
    path = getattr(collector, "path", None)
    if not _in_upstream(path):
        yield
        return
    with pytest.MonkeyPatch.context() as monkeypatch:
        for name, module in _aliases().items():
            monkeypatch.setitem(sys.modules, name, module)
        if path.resolve() == _SIGNIFICANCE:
            with _sample_in_place():
                yield
        else:
            yield


@pytest.fixture(autouse=True)
def _upstream_modules(request, monkeypatch):
    if _in_upstream(request.node.path):
        for name, module in _aliases().items():
            monkeypatch.setitem(sys.modules, name, module)


def pytest_collection_modifyitems(items):
    if "SACREBLEU_DOWNLOADS" in os.environ:
        return
    skip = pytest.mark.skip(reason="downloads test sets; set SACREBLEU_DOWNLOADS to run it")
    for item in items:
        if _in_upstream(item.path) and item.name.startswith(_DOWNLOADS):
            item.add_marker(skip)


@pytest.fixture(scope="session")
def original():
    """The reference library, when installed."""
    return pytest.importorskip("sacrebleu")
