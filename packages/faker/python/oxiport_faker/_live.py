"""The Rust code, or what stands in for it."""

from __future__ import annotations

from oxiport_faker import _models

NOT_MINE = object()

try:
    from oxiport_faker import _core

    if not _core.is_home():
        raise ImportError("subinterpreter")
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    from oxiport_faker import _plain as _core


def breathe() -> None:
    """Do nothing. Rust calls it in long loops, because Python lets other threads run at every call."""


rust = _core.Engine(NOT_MINE, breathe)
rust.learn_shapes(_models.MODELS, _models.METHOD)

__version__ = _core.__version__
