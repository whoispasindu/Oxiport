"""Point upstream imports at the port only while collecting and running their tests."""

from __future__ import annotations

import importlib
import sys
from pathlib import Path

import pytest

import oxiport_pdfminer
from oxiport_pdfminer import high_level, tools
from oxiport_pdfminer.tools import dumppdf, pdf2txt

HERE = Path(__file__).resolve().parent
SAMPLES = HERE / "samples"
sys.path.insert(0, str(HERE))


def _sample(path):
    if not SAMPLES.is_dir():
        pytest.skip("python scripts/samples.py pdfminer-six downloads the sample files")
    return str(SAMPLES / path.removeprefix("../samples/"))


def _pages(path, *args, **kwargs):
    if isinstance(path, str) and path.startswith("samples/"):
        path = _sample(path[8:])
    return high_level.extract_pages(path, *args, **kwargs)


def _aliases():
    parts = {"pdfminer": oxiport_pdfminer, "tools": tools, "tools.pdf2txt": pdf2txt, "tools.dumppdf": dumppdf}
    for f in Path(oxiport_pdfminer.__file__).parent.glob("*.py"):
        if not f.stem.startswith("_"):
            parts["pdfminer." + f.stem] = importlib.import_module("oxiport_pdfminer." + f.stem)
    for name in ("helpers", "tempfilepath"):
        parts["tests." + name] = importlib.import_module("upstream." + name)
    parts["tests.helpers"].absolute_sample_path = _sample
    return parts


@pytest.hookimpl(hookwrapper=True)
def pytest_make_collect_report(collector):
    if HERE / "upstream" in getattr(collector, "path", HERE).parents:
        with pytest.MonkeyPatch.context() as patch:
            for key, value in _aliases().items():
                patch.setitem(sys.modules, key, value)
            yield
    else:
        yield


@pytest.fixture(autouse=True)
def upstream_modules(request, monkeypatch):
    if HERE / "upstream" in request.node.path.parents:
        for key, value in _aliases().items():
            monkeypatch.setitem(sys.modules, key, value)
        if request.node.path.name == "test_converter.py":
            monkeypatch.setattr(request.module, "extract_pages", _pages)


@pytest.fixture(scope="session")
def original():
    """Load the original distribution only in comparison tests."""
    package = pytest.importorskip("pdfminer")
    importlib.import_module("pdfminer.high_level")
    return package


def pytest_collection_modifyitems(items):
    for item in items:
        if (
            sys.platform == "win32"
            and item.path.name == "test_tools_dumppdf.py"
            and item.name in ("test_encryption_aes128", "test_encryption_aes256")
        ):
            item.add_marker(
                pytest.mark.xfail(
                    raises=PermissionError, reason="Windows locks the open NamedTemporaryFile", strict=True
                )
            )
