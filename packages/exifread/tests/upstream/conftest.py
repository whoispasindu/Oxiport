"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import contextlib
import importlib
import pkgutil
import sys
from pathlib import Path
from typing import TYPE_CHECKING

import pytest

import oxiport_exifread

if TYPE_CHECKING:
    from collections.abc import Iterator

UPSTREAM_DIR = Path(__file__).resolve().parent
RESOURCES_DIR = UPSTREAM_DIR / "resources"
UPSTREAM_COMMIT = "93b807e47ab79d39bd3f5fcff2a10339a34b70b8"
MISSING_RESOURCES = (
    f"Upstream test photos are missing at {RESOURCES_DIR}.\n"
    f"Clone https://github.com/ianare/exif-py at commit {UPSTREAM_COMMIT} "
    "and copy its tests/resources directory there:\n"
    "  git clone https://github.com/ianare/exif-py\n"
    f"  git -C exif-py checkout {UPSTREAM_COMMIT}\n"
    f"  cp -r exif-py/tests/resources {RESOURCES_DIR}"
)

PORT: dict[str, object] = {"exifread": oxiport_exifread}
for _module_info in pkgutil.walk_packages(
    oxiport_exifread.__path__,
    prefix=f"{oxiport_exifread.__name__}.",
):
    _suffix = _module_info.name.removeprefix(f"{oxiport_exifread.__name__}.")
    if not any(part.startswith("_") for part in _suffix.split(".")):
        PORT[f"exifread.{_suffix}"] = importlib.import_module(_module_info.name)


@contextlib.contextmanager
def _port_as_exifread() -> Iterator[None]:
    saved = {name: module for name, module in sys.modules.items() if name.split(".")[0] == "exifread"}
    for name in saved:
        del sys.modules[name]
    sys.modules.update(PORT)
    try:
        yield
    finally:
        for name in list(sys.modules):
            if name.split(".")[0] == "exifread":
                del sys.modules[name]
        sys.modules.update(saved)


def pytest_ignore_collect(collection_path):
    resolved = Path(collection_path).resolve()
    if (resolved == UPSTREAM_DIR or UPSTREAM_DIR in resolved.parents) and (
        not RESOURCES_DIR.is_dir() or not any(RESOURCES_DIR.iterdir())
    ):
        pytest.exit(MISSING_RESOURCES, returncode=1)
    return None


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector):
    with _port_as_exifread():
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_setup(item):
    with _port_as_exifread():
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_call(item):
    with _port_as_exifread():
        return (yield)


def pytest_collection_modifyitems(items):
    for item in items:
        if UPSTREAM_DIR not in Path(item.path).resolve().parents:
            continue
        module = getattr(item, "module", None)
        exifread_module = getattr(module, "exifread", None)
        if exifread_module is not None:
            assert exifread_module is oxiport_exifread
        process_file = getattr(module, "process_file", None)
        if callable(process_file):
            assert process_file is oxiport_exifread.process_file
