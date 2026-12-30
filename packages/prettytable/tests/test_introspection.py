"""Checks that Python metadata changes leave the Rust path available."""

from __future__ import annotations

import builtins
import contextlib
import importlib
import typing
import warnings
from typing import Any

import pytest

import oxiport_prettytable as port
from oxiport_prettytable import PrettyTable, _fast


def test_introspection_keeps_fast_path(monkeypatch: pytest.MonkeyPatch, fast_calls: list) -> None:
    """Checks Python metadata changes after the Rust guard has been initialized."""
    table = PrettyTable(["A"])
    table.add_rows([[1], ["café"]])
    monkeypatch.setattr(builtins, "_", object(), raising=False)
    imports = ("fractions", "email.mime.text", "html.parser", "oxiport_prettytable.colortable")
    modules = [importlib.import_module(name) for name in imports]
    namespace = vars(port.prettytable)
    sentinel = object()
    old = namespace.get("ALL", sentinel)
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", DeprecationWarning)
            _ = port.prettytable.ALL
        for module in (port, port.prettytable, modules[-1], _fast):
            for obj in list(vars(module).values()):
                if getattr(obj, "__module__", None) == module.__name__:
                    inspect_hints(obj)
                    if isinstance(obj, type):
                        for member in list(vars(obj).values()):
                            inspect_hints(member)
        monkeypatch.setattr(PrettyTable, "__doc__", "Table.")
        table.get_string()
        table.get_html_string()
        table.get_csv_string()
        assert fast_calls[-3:] == [("text_table", True), ("html_body", True), ("csv_body", True)]
    finally:
        if old is sentinel:
            namespace.pop("ALL", None)
        else:
            namespace["ALL"] = old


def inspect_hints(obj: Any) -> None:
    """Reads metadata wherever upstream supplies it."""
    _ = obj.__doc__
    if isinstance(obj, property):
        for member in (obj.fget, obj.fset, obj.fdel):
            if member is not None:
                inspect_hints(member)
    elif callable(obj):
        with contextlib.suppress(NameError, TypeError):
            typing.get_type_hints(obj)
