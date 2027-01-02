"""Run parso's tests with the port, keeping the original available for comparisons."""

from __future__ import annotations

import os
import sys
from pathlib import Path
from types import ModuleType

import pytest

import oxiport_parso as port

_HERE = Path(__file__).parent
_UPSTREAM = _HERE / "upstream"


def _modules(name: str) -> dict[str, ModuleType]:
    return {k: m for k, m in sys.modules.copy().items() if k.partition(".")[0] == name}


def _aliases() -> dict[str, ModuleType]:
    return {k.removeprefix("oxiport_"): m for k, m in _modules("oxiport_parso").items()}


_saved = _modules("parso")
sys.modules.update(_aliases())


def pytest_collection_finish() -> None:
    """Limit the temporary aliases to collection and upstream test calls."""
    for name in _modules("parso"):
        del sys.modules[name]
    sys.modules.update(_saved)


@pytest.fixture(autouse=True)
def _upstream(request: pytest.FixtureRequest, monkeypatch: pytest.MonkeyPatch) -> None:
    if _UPSTREAM in request.node.path.parents:
        for name, module in _aliases().items():
            monkeypatch.setitem(sys.modules, name, module)
        request.getfixturevalue("clean_parso_cache")
        if request.node.originalname == "test_on_itself":
            walk = os.walk

            def sources(path):
                if Path(path) == _UPSTREAM / "parso":
                    path = Path(port.__file__).parent
                return walk(path)

            monkeypatch.setattr(os, "walk", sources)


@pytest.fixture(scope="session")
def original() -> ModuleType:
    """The original library, if installed."""
    return pytest.importorskip("parso")
