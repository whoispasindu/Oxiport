"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import contextlib
import os
import shutil
import sys
import sysconfig
from collections.abc import Generator, Iterator
from pathlib import Path
from typing import Any

import pytest

import oxiport_ftfy

UPSTREAM = Path(__file__).parent / "upstream"


@pytest.fixture(scope="session", autouse=True)
def ftfy_command(tmp_path_factory: pytest.TempPathFactory) -> Iterator[None]:
    """Provide the port's command under the name that the upstream tests run, with UTF-8 output on Windows too."""
    command = shutil.which("oxiport-ftfy", path=sysconfig.get_path("scripts"))
    assert command is not None
    folder = tmp_path_factory.mktemp("bin")
    shutil.copy(command, folder / Path(command).name.replace("oxiport-", ""))
    with pytest.MonkeyPatch.context() as patch:
        patch.setenv("PYTHONUTF8", "1")
        patch.setenv("PATH", str(folder), prepend=os.pathsep)
        yield


@contextlib.contextmanager
def port_as_ftfy(path: Path) -> Iterator[None]:
    """Make `import ftfy` give the port in upstream tests."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    original = {name: module for name, module in sys.modules.items() if name.split(".")[0] == "ftfy"}
    port = {name: module for name, module in sys.modules.items() if name.split(".")[0] == "oxiport_ftfy"}
    for name in original:
        del sys.modules[name]
    renamed = {name.removeprefix("oxiport_"): module for name, module in port.items()}
    sys.modules.update(renamed)
    try:
        yield
    finally:
        for name in renamed:
            del sys.modules[name]
        sys.modules.update(original)


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    for item in items:
        module = getattr(item, "module", None)
        if item.path.parent == UPSTREAM and hasattr(module, "fix_text"):
            assert module.fix_text is oxiport_ftfy.fix_text


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector: pytest.Collector) -> Generator[None, Any, Any]:
    with port_as_ftfy(collector.path):
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol(item: pytest.Item) -> Generator[None, Any, Any]:
    with port_as_ftfy(item.path):
        return (yield)
