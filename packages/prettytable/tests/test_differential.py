"""Compares the port with the original library on random tables and options."""

from __future__ import annotations

import copy
import datetime
import math
import random
import re
from collections.abc import Callable
from types import ModuleType
from typing import Any

import pytest

import oxiport_prettytable as port

CELLS: list[Any] = [
    None,
    True,
    False,
    0,
    1,
    -42,
    123456,
    10**25,
    0.0,
    -0.0,
    3.14159,
    -2.5,
    1e18,
    "",
    "a",
    "None",
    "hello world",
    "a-b-c-d-e-f",
    "line1\nline2",
    "a\n\nb",
    "col1\tcol2",
    "x\ry\tz",
    "<b>&'\"</b>",
    'a,b,"c"',
    "café",
    "cafe\u0301",
    "東京",
    "\U0001f468\u200d\U0001f469\u200d\U0001f467",
    "\x1b[31mred\x1b[0m",
    "\x1b]8;;https://example.com\x1b\\link\x1b]8;;\x1b\\",
    "Lorem ipsum dolor sit amet, consetetur-sadipscing elitr",
]

ODD_CELLS: list[Any] = [
    math.nan,
    math.inf,
    -math.inf,
    "\ud800",
    datetime.date(2025, 5, 1),
    (1, 2),
    {"k": "v"},
    b"bytes",
]

STYLES = [
    "DEFAULT",
    "MSWORD_FRIENDLY",
    "PLAIN_COLUMNS",
    "MARKDOWN",
    "ORGMODE",
    "DOUBLE_BORDER",
    "SINGLE_BORDER",
    "RST",
]
HRULES = ["FRAME", "ALL", "NONE", "HEADER"]
VRULES = ["FRAME", "ALL", "NONE"]
HEADER_STYLES = [None, "cap", "title", "upper", "lower"]
ALIGNS = ["l", "c", "r"]
VALIGNS = ["t", "m", "b"]


class OwnStr(str):
    pass


class OwnInt(int):
    pass


def make_spec(rng: random.Random, odd: bool) -> dict[str, Any]:
    """Builds a random table configuration and row data."""
    ncols = rng.choice([1, 2, 3, 4, 5])
    nrows = rng.choice([0, 1, 2, 3, 6, 12])
    fields = [rng.choice([f"Col {i}", f"c{i}", f"H<{i}>", f"名{i}", ""]) + str(i) for i in range(ncols)]
    pool = [*CELLS, *ODD_CELLS, OwnStr("sub"), OwnInt(7)] if odd else CELLS
    rows = [[copy.deepcopy(rng.choice(pool)) for _ in range(ncols)] for _ in range(nrows)]
    dividers = [rng.random() < 0.25 for _ in range(nrows)]

    spec: dict[str, Any] = {
        "fields": fields,
        "rows": rows,
        "dividers": dividers,
        "style": rng.choice(STYLES) if rng.random() < 0.6 else None,
        "header": rng.choice([True, False]),
        "use_header_width": rng.choice([True, False]),
        "header_style": rng.choice(HEADER_STYLES),
        "border": rng.choice([True, False]),
        "preserve_internal_border": rng.choice([True, False]),
        "hrules": rng.choice(HRULES),
        "vrules": rng.choice(VRULES),
        "padding_width": rng.choice([0, 1, 2]),
        "left_padding_width": rng.choice([None, 0, 1, 3]),
        "right_padding_width": rng.choice([None, 0, 1, 2]),
        "align": [rng.choice(ALIGNS) for _ in range(ncols)],
        "valign": [rng.choice(VALIGNS) for _ in range(ncols)],
        "title": rng.choice([None, "Title", "Line 1\nLine 2", "A & <B>", "\x1b[34mBlue\x1b[0m"]),
        "print_empty": rng.choice([True, False]),
        "break_on_hyphens": rng.choice([True, False]),
        "xhtml": rng.choice([True, False]),
        "format": rng.choice([True, False]),
        "escape_header": rng.choice([True, False]),
        "escape_data": rng.choice([True, False]),
        "attributes": rng.choice([{}, {"class": "t", "data-x": "a<b&c"}]),
        "int_format": {f: rng.choice(["", "4", "05"]) for f in fields if rng.random() < 0.35},
        "float_format": {f: rng.choice(["", ".2", "06.1", "4.2"]) for f in fields if rng.random() < 0.35},
        "none_format": {f: rng.choice(["", "N/A", "-"]) for f in fields if rng.random() < 0.35},
        "min_width": {f: rng.choice([1, 4, 12]) for f in fields if rng.random() < 0.25},
        "max_width": {f: rng.choice([4, 10, 20]) for f in fields if rng.random() < 0.3},
        "min_table_width": rng.choice([None, 10, 45]) if rng.random() < 0.25 else None,
        "max_table_width": rng.choice([None, 25, 60]) if rng.random() < 0.25 else None,
        "subset": [f for f in fields if rng.random() < 0.6] if rng.random() < 0.3 else None,
        "start": rng.choice([0, 1]) if nrows > 1 and rng.random() < 0.25 else 0,
        "end": rng.choice([None, max(1, nrows - 1)]) if rng.random() < 0.25 else None,
        "oldsortslice": rng.choice([True, False]),
        "use_custom": rng.random() < 0.1,
    }
    return spec


def build_table(lib: ModuleType, spec: dict[str, Any]) -> Any:
    """Instantiates and configures a PrettyTable from `spec`."""
    table = lib.PrettyTable(spec["fields"])
    if spec["style"] is not None:
        table.set_style(getattr(lib.TableStyle, spec["style"]))
    table.header = spec["header"]
    table.use_header_width = spec["use_header_width"]
    table.header_style = spec["header_style"]
    table.border = spec["border"]
    table.preserve_internal_border = spec["preserve_internal_border"]
    table.hrules = getattr(lib.HRuleStyle, spec["hrules"])
    table.vrules = getattr(lib.VRuleStyle, spec["vrules"])
    table.padding_width = spec["padding_width"]
    if spec["left_padding_width"] is not None:
        table.left_padding_width = spec["left_padding_width"]
    if spec["right_padding_width"] is not None:
        table.right_padding_width = spec["right_padding_width"]
    for field, al, val in zip(spec["fields"], spec["align"], spec["valign"], strict=True):
        table.align[field] = al
        table.valign[field] = val
    if spec["title"] is not None:
        table.title = spec["title"]
    table.print_empty = spec["print_empty"]
    table.break_on_hyphens = spec["break_on_hyphens"]
    table.xhtml = spec["xhtml"]
    table.format = spec["format"]
    table.escape_header = spec["escape_header"]
    table.escape_data = spec["escape_data"]
    table.attributes = dict(spec["attributes"])
    if spec["int_format"]:
        table.int_format = dict(spec["int_format"])
    if spec["float_format"]:
        table.float_format = dict(spec["float_format"])
    if spec["none_format"]:
        table.none_format = dict(spec["none_format"])
    if spec["use_custom"]:
        table.custom_format = {spec["fields"][0]: lambda f, v: f"<{v}>"}
    if spec["min_width"]:
        table.min_width = dict(spec["min_width"])
    if spec["max_width"]:
        table.max_width = dict(spec["max_width"])
    if spec["min_table_width"] is not None:
        table.min_table_width = spec["min_table_width"]
    if spec["max_table_width"] is not None:
        table.max_table_width = spec["max_table_width"]
    if spec["subset"] is not None:
        table.fields = list(spec["subset"])
    table.start = spec["start"]
    if spec["end"] is not None:
        table.end = spec["end"]
    table.oldsortslice = spec["oldsortslice"]
    if any(spec["dividers"]):
        for row, div in zip(spec["rows"], spec["dividers"], strict=True):
            table.add_row(row, divider=div)
    else:
        table.add_rows(spec["rows"])
    return table


def show_error(err: BaseException | None) -> Any:
    """Captures the exception and each link in its chain."""
    if err is None:
        return None
    return (
        type(err).__name__,
        str(err).replace("oxiport_prettytable", "prettytable"),
        show_error(err.__cause__),
        show_error(err.__context__),
        err.__suppress_context__,
    )


def snapshot(value: Any) -> Any:
    """Compares types, values, collection order and observable dictionary state."""
    kind = type(value)
    name = (kind.__module__.replace("oxiport_prettytable", "prettytable"), kind.__qualname__)
    if isinstance(value, dict):
        items = tuple((snapshot(k), snapshot(v)) for k, v in value.items())
        return name, items, snapshot(getattr(value, "__dict__", None))
    if isinstance(value, (list, tuple)):
        return name, tuple(map(snapshot, value))
    if isinstance(value, str):
        return name, re.sub(r"id=[0-9a-f]+", "id=<generated>", value)
    if isinstance(value, float):
        return name, value.hex()
    if callable(value):
        return name, value.__qualname__
    return name, value


def run_one(work: Callable[[ModuleType], Any], lib: ModuleType) -> tuple[str, Any]:
    """Executes `work` against `lib` and captures value or exception details."""
    try:
        return ("ok", snapshot(work(lib)))
    except Exception as err:
        return ("error", show_error(err))


def assert_same(original: ModuleType, name: str, seed: int, work: Callable[[ModuleType], Any]) -> None:
    """Asserts that the original and port produce identical outputs and errors."""
    first = run_one(work, original)
    second = run_one(work, port)
    assert first == second, (name, seed, repr(first)[:600], repr(second)[:600])


def render_all(lib: ModuleType, spec: dict[str, Any]) -> dict[str, Any]:
    """Renders all supported formats and records post-render table attributes."""
    table = build_table(lib, spec)
    operations = {
        "text": table.get_string,
        "html": table.get_html_string,
        "html_fmt": lambda: table.get_html_string(format=not spec["format"]),
        "latex": table.get_latex_string,
        "latex_fmt": lambda: table.get_latex_string(format=not spec["format"]),
        "wiki": table.get_mediawiki_string,
        "csv": table.get_csv_string,
        "csv_tab": lambda: table.get_csv_string(delimiter="\t"),
    }
    widths = table._widths
    rows = table._rows
    dividers = table._dividers
    result = {}
    for name, fn in operations.items():
        result[name] = run_one(lambda _, work=fn: work(), lib)
        result[f"{name} attributes"] = snapshot(vars(table))
    result["identities"] = (table._widths is widths, table._rows is rows, table._dividers is dividers)
    return result


@pytest.mark.parametrize("seed", range(8))
def test_random_tables(original: ModuleType, seed: int) -> None:
    """Compares text, HTML, LaTeX, MediaWiki, CSV, and attributes on random tables."""
    rng = random.Random(seed)
    for _ in range(25):
        spec = make_spec(rng, odd=False)
        assert_same(original, "random", seed, lambda lib, s=spec: render_all(lib, s))


@pytest.mark.parametrize("seed", range(4))
def test_random_odd_tables(original: ModuleType, seed: int) -> None:
    """Compares tables containing odd values, subclasses, NaN, inf, and lone surrogates."""
    rng = random.Random(seed + 100)
    for _ in range(20):
        spec = make_spec(rng, odd=True)
        assert_same(original, "odd", seed, lambda lib, s=spec: render_all(lib, s))
