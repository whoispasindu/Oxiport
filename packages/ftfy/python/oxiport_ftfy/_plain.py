"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from __future__ import annotations

from importlib.metadata import version
from typing import Any

__version__ = version("oxiport-ftfy")


def fix_text(*args: Any) -> Any:
    """Leave every text to Python."""
    return NotImplemented


fix_and_explain = fix_encoding_and_explain = unescape_html = decode_inconsistent_utf8 = fix_text
badness = is_bad = decode_variants = fix_text
