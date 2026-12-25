"""Gives the tests the original library, also when the original tests have put the port in its place."""

from __future__ import annotations

import codecs
import importlib
import sys
from types import ModuleType

import pytest

_SUBMODULES = ("cli", "codec", "compat", "core", "idnadata", "intranges", "package_data", "uts46data")


def _names() -> list[str]:
    return [name for name in sys.modules if name.partition(".")[0] == "idna"]


@pytest.fixture(scope="session")
def _original_modules() -> dict[str, ModuleType]:
    others = {name: sys.modules.pop(name) for name in _names()}
    try:
        pytest.importorskip("idna.core")
        for name in _SUBMODULES:
            importlib.import_module("idna." + name)
        codecs.unregister(sys.modules["idna.codec"].search_function)
        return {name: sys.modules[name] for name in _names()}
    finally:
        for name in _names():
            del sys.modules[name]
        sys.modules.update(others)


@pytest.fixture
def original(_original_modules: dict[str, ModuleType], monkeypatch: pytest.MonkeyPatch) -> ModuleType:
    """The original library, which finds its own modules as long as the test runs."""
    for name, module in _original_modules.items():
        monkeypatch.setitem(sys.modules, name, module)
    return _original_modules["idna"]
