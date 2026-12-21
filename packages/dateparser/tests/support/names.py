"""Make the names of the original library mean the port, in tests only."""

from __future__ import annotations

import importlib
import importlib.util
import sys
from importlib.machinery import ModuleSpec
from types import ModuleType
from typing import Any

PORT = "oxiport_dateparser"
MOVED = {"dateparser": PORT, "dateparser_data": f"{PORT}.dateparser_data", "dateparser_cli": f"{PORT}.dateparser_cli"}


class PortLoader:
    """Load a module of the original by handing out the port's module."""

    def __init__(self, name: str) -> None:
        self.name = name

    def create_module(self, spec: ModuleSpec) -> ModuleType:
        module = importlib.import_module(self.name)
        self.spec = module.__spec__
        return module

    def exec_module(self, module: ModuleType) -> None:
        module.__spec__ = self.spec


class PortFinder:
    """Find the original's modules in the port."""

    @staticmethod
    def find_spec(name: str, path: Any = None, target: Any = None) -> ModuleSpec | None:
        top, dot, rest = name.partition(".")
        if top not in MOVED:
            return None
        port = MOVED[top] + dot + rest
        if importlib.util.find_spec(port) is None:
            return None
        return ModuleSpec(name, PortLoader(port), is_package=True)


def install() -> None:
    """Resolve the original's names to the port."""
    sys.meta_path.insert(0, PortFinder)


def remove() -> dict[str, ModuleType]:
    """Stop resolving them, and return the modules imported under those names."""
    if PortFinder in sys.meta_path:
        sys.meta_path.remove(PortFinder)
    return take_modules()


def take_modules() -> dict[str, ModuleType]:
    """Forget the modules imported under the original's names and return them."""
    names = [name for name in sys.modules if name.partition(".")[0] in MOVED]
    return {name: sys.modules.pop(name) for name in names}
