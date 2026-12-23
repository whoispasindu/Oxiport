"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import contextlib
import os
import sys
from collections.abc import Generator, Iterator
from pathlib import Path
from typing import Any

import pytest

import oxiport_chardet.cli
import oxiport_chardet.equivalences

UPSTREAM = Path(__file__).parent / "upstream"
SAMPLES = UPSTREAM / "tests" / "data"
NEEDS_SAMPLES = (
    "test_all_test_data_pairs_have_models",
    "test_demote_niche_latin_stands_down_on_sparse_evidence",
    "test_none_none_files_have_correct_mime_types",
)
COMMAND = "from oxiport_chardet.cli import main\n\nif __name__ == '__main__':\n    main()\n"

collect_ignore = [] if SAMPLES.is_dir() else [str(UPSTREAM / "tests" / "test_accuracy.py")]


def pytest_configure(config: pytest.Config) -> None:
    config.addinivalue_line("markers", "serial: upstream tests that must not run at the same time as others")
    sys.path.insert(0, str(UPSTREAM))


@pytest.fixture(scope="session", autouse=True)
def chardet_command(tmp_path_factory: pytest.TempPathFactory) -> Iterator[None]:
    """Make `python -m chardet` run the port's command."""
    package = tmp_path_factory.mktemp("path") / "chardet"
    package.mkdir()
    (package / "__init__.py").write_text("from oxiport_chardet import *\n")
    (package / "__main__.py").write_text(COMMAND)
    (package / "cli.py").write_text(COMMAND)
    with pytest.MonkeyPatch.context() as patch:
        patch.setenv("PYTHONPATH", str(package.parent), prepend=os.pathsep)
        yield


def _of_package(package: str) -> dict[str, Any]:
    return {name: module for name, module in sys.modules.items() if name.split(".")[0] == package}


@contextlib.contextmanager
def port_as_chardet(path: Path) -> Iterator[None]:
    """Make `import chardet` give the port in upstream tests."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    original = _of_package("chardet")
    for name in original:
        del sys.modules[name]
    port = _of_package("oxiport_chardet")
    sys.modules.update({name.removeprefix("oxiport_"): module for name, module in port.items()})
    try:
        yield
    finally:
        for name in _of_package("chardet"):
            del sys.modules[name]
        sys.modules.update(original)


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    for item in items:
        if not item.path.is_relative_to(UPSTREAM):
            continue
        used = getattr(getattr(item, "module", None), "chardet", None)
        assert used is None or used is oxiport_chardet
        if not SAMPLES.is_dir() and getattr(item, "originalname", "") in NEEDS_SAMPLES:
            item.add_marker(pytest.mark.skip(reason="needs upstream's sample files"))


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector: pytest.Collector) -> Generator[None, Any, Any]:
    with port_as_chardet(collector.path):
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol(item: pytest.Item) -> Generator[None, Any, Any]:
    with port_as_chardet(item.path):
        return (yield)
