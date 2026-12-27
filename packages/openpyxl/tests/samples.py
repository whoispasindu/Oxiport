"""Random workbooks and random, partly broken XML for the tests that compare both libraries."""

from __future__ import annotations

import datetime as dt
import decimal
import importlib
import io
import random
import zipfile
from fractions import Fraction
from types import ModuleType
from typing import Any

NS = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
FORMATS = ["General", "0.00", "yyyy-mm-dd", "h:mm:ss", "[hh]:mm:ss", "[$-409]d-mmm;@", "@"]
TEXTS = [
    "",
    "a",
    " lead",
    "trail ",
    "é<&>\"'",
    "\n",
    "a\rb",
    "tab\tx",
    "\u2003x",
    "\x85",
    "=A1+1",
    '="é"&B2',
    "=",
    "#N/A",
]
TEXTS += ["😀", "x_x000D_", "\u200b", "\ufeff", "a" * 40, "1", "TRUE", "2024-01-02", "]]>", "&amp;", "\xa0", "漢字" * 5]
NUMBERS = [0, 1, -1, 10**15, 10**16, 2**53 + 1, 2**63, -0.0, 0.1, 1 / 3, 1e300, 5e-324, 1e-5, 123456.789, True, False]
NUMBERS += [float("nan"), float("inf"), decimal.Decimal("1.10")]
DATES = [
    dt.datetime(1900, 1, 1),
    dt.datetime(2024, 2, 29, 23, 59, 59, 999999),
    dt.date(1904, 1, 1),
    dt.date(9999, 12, 31),
]
DATES += [
    dt.time(0, 0),
    dt.time(12, 30, 1, 5),
    dt.timedelta(days=2, seconds=7),
    dt.timedelta(days=-1),
    dt.datetime(1900, 3, 1),
]
REFUSED = ["\x01", "x" * 32768, b"bytes", Fraction(1, 2), [1], object, dt.datetime(2024, 1, 2, tzinfo=dt.timezone.utc)]
PARTS = ["cell", "styles", "comments", "worksheet.formula", "cell.rich_text", "cell.text"]
CHANGES = {
    "bold": lambda lib, ws, cell, value: setattr(cell, "font", lib["styles"].Font(bold=True)),
    "fill": lambda lib, ws, cell, value: setattr(cell, "fill", lib["styles"].PatternFill("solid", fgColor="FF00FF")),
    "format": lambda lib, ws, cell, value: setattr(cell, "number_format", FORMATS[cell.row % len(FORMATS)]),
    "link": lambda lib, ws, cell, value: setattr(cell, "hyperlink", "http://a.b/?x=1&y=2"),
    "comment": lambda lib, ws, cell, value: setattr(cell, "comment", lib["comments"].Comment("hi", "me")),
    "height": lambda lib, ws, cell, value: setattr(ws.row_dimensions[cell.row], "height", 12.5),
    "hide": lambda lib, ws, cell, value: setattr(ws.row_dimensions[cell.row + 20], "hidden", True),
    "merge": lambda lib, ws, cell, value: ws.merge_cells(range_string=f"{cell.coordinate}:M30"),
    "value": lambda lib, ws, cell, value: setattr(cell, "value", value),
    "far": lambda lib, ws, cell, value: ws.cell(cell.row * 10, cell.column * 5, value),
    "type": lambda lib, ws, cell, value: setattr(cell, "data_type", "s" if cell.row % 2 else "n"),
    "delete": lambda lib, ws, cell, value: ws.delete_rows(cell.row),
    "array": lambda lib, ws, cell, value: setattr(
        cell, "value", lib["worksheet.formula"].ArrayFormula(f"{cell.coordinate}:M30", "=SUM(A1)")
    ),
    "rich": lambda lib, ws, cell, value: setattr(
        cell,
        "value",
        lib["cell.rich_text"].CellRichText(
            "a", lib["cell.rich_text"].TextBlock(lib["cell.text"].InlineFont(b=True), "b")
        ),
    ),
}


def parts_of(library: ModuleType) -> dict[str, ModuleType]:
    return {name: importlib.import_module(f"{library.__name__}.{name}") for name in PARTS}


def value(rng: random.Random, refused: float) -> Any:
    if rng.random() < refused:
        return rng.choice(REFUSED)
    return rng.choice(
        [None, rng.random(), rng.randrange(-(10**6), 10**6), *map(rng.choice, (TEXTS, TEXTS, NUMBERS, DATES))]
    )


def rows(rng: random.Random, refused: float = 0.02) -> list[list[Any]]:
    """Rows of values. The part `refused` of them is nothing that a cell can hold."""
    return [[value(rng, refused) for _ in range(rng.choice([0, 1, 3, 8, 16]))] for _ in range(rng.choice([1, 5, 15]))]


def changes(rng: random.Random) -> list[tuple[Any, ...]]:
    """Kinds of changes, each with the row and column of a cell and a value."""
    count = rng.choice([0, 3, 9])
    return [
        (rng.choice(list(CHANGES)), rng.randrange(1, 20), rng.randrange(1, 10), value(rng, 0)) for _ in range(count)
    ]


def fill(library: ModuleType, sheet: Any, content: list[list[Any]], changed: list[tuple[Any, ...]]) -> list[str]:
    """Put the rows and changes into a sheet. Gives the errors."""
    parts, errors = parts_of(library), []
    for row in content:
        try:
            sheet.append(row)
        except (TypeError, ValueError) as error:
            errors.append(str(error).replace("oxiport_", ""))
    for kind, row, column, new in changed:
        try:
            CHANGES[kind](parts, sheet, sheet.cell(row, column), new)
        except (AttributeError, TypeError, ValueError) as error:
            errors.append(str(error).replace("oxiport_", ""))
    return errors


def saved(workbook: Any) -> bytes:
    out = io.BytesIO()
    workbook.save(out)
    return out.getvalue()


def attribute(rng: random.Random, name: str, content: Any, share: float = 0.98) -> str:
    quote = rng.choice("\"'")
    return f" {name}{rng.choice(['=', ' = '])}{quote}{content}{quote}" if rng.random() < share else ""


def cell_xml(rng: random.Random, p: str, name: str) -> str:
    odd = rng.random() < 0.03
    kind = rng.choice(["n", "", "s", "str", "b", "e", "d", "inlineStr", "x" if odd else "n"])
    values = {
        "s": ["0", "1", "2", "99" if odd else "3"],
        "b": ["0", "1"],
        "e": ["#N/A"],
        "d": ["2024-01-02", "03:04:05"],
    }
    values["str"] = ["abc", " x ", "&lt;é&gt;", "a\nb", "&#10;", "😀"]
    numbers = ["1", "0", "-5", "1.5", "45293.127", "59", "60", "61.25", "1E-3", "007", "nan" if odd else "3000000"]
    text = rng.choice(values.get(kind, numbers))
    inner = rng.choice([f"<{p}v>{text}</{p}v>"] * 9 + [f"<{p}v/>", ""])
    if kind == "inlineStr":
        inner = rng.choice([f"<{p}is><{p}t>in &amp; é</{p}t></{p}is>", f"<{p}is/>", inner])
    if rng.random() < 0.15:
        shared = f'<{p}f t="shared" ref="A1:C9" si="0">B2*2</{p}f>'
        inner = rng.choice([f"<{p}f>SUM(A1:B2)&lt;1</{p}f>", f"<{p}f/>", shared, f'<{p}f t="shared" si="0"/>']) + inner
    head = attribute(rng, "r", rng.choice(["a1", "$A$1", "1", ""]) if odd else name) + attribute(
        rng, "s", rng.randrange(7), 0.5
    )
    return f"<{p}c{head}{attribute(rng, 't', kind) if kind else ''}>{inner}</{p}c>" if inner else f"<{p}c{head}/>"


def row_xml(rng: random.Random, p: str, number: int) -> str:
    odd = rng.random() < 0.03
    head = attribute(rng, "r", rng.choice([0, "", "x", 5]) if odd else number, 0.9)
    head += rng.choice(
        ["", "", "", ' spans="1:4"', ' ht="20" customHeight="1"', ' hidden="1"', ' s="2" customFormat="1"']
    )
    cells = [cell_xml(rng, p, f"{letter}{number}") for letter in "ABDEHZ"[: rng.choice([0, 1, 4, 6])]]
    if odd:
        cells.append(rng.choice(["text", "<!-- </row> -->", "<extra/>", "<![CDATA[</row>]]>"]))
    return f"<{p}row{head}>{''.join(cells)}</{p}row>" if cells else f"<{p}row{head}/>"


def sheet_xml(rng: random.Random, p: str) -> bytes:
    body = "".join(row_xml(rng, p, i * rng.choice([1, 1, 2])) for i in range(1, rng.choice([1, 2, 6, 13])))
    xml = rng.choice(['<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\r\n', "", "\ufeff"])
    xml += f'<{p}worksheet xmlns{":x" if p else ""}="{NS}" xmlns:r="http://r">'
    xml += rng.choice(["", f'<{p}dimension ref="A1:H20"/>', f'<{p}cols><{p}col min="1" max="3" width="9"/></{p}cols>'])
    xml += f"<{p}sheetData>{body}</{p}sheetData>"
    xml += rng.choice(["", f'<{p}mergeCells><{p}mergeCell ref="B2:C3"/></{p}mergeCells>']) + f"</{p}worksheet>"
    odd = rng.random()
    if odd < 0.1:
        cut = rng.randrange(len(xml))
        xml = xml[:cut] + rng.choice(["", "<", "&", "</row>"]) + xml[cut + rng.randrange(3) :]
    elif odd < 0.15 and "<?xml" not in xml:
        xml = '<!DOCTYPE worksheet [<!ENTITY a "b">]>' + xml.lstrip("\ufeff")
    elif odd < 0.2:
        return xml.replace("UTF-8", "UTF-16").lstrip("\ufeff").encode("utf-16")
    return xml.encode()


def odd_file(original: ModuleType, rng: random.Random) -> bytes:
    """An Excel file with random XML in its sheet and its shared strings."""
    workbook, p = original.Workbook(), rng.choice(["", "", "x:"])
    for column, number_format in enumerate(FORMATS, 1):
        workbook.active.cell(1, column, 1.5).number_format = number_format
    with zipfile.ZipFile(io.BytesIO(saved(workbook))) as archive:
        files = {name: archive.read(name) for name in archive.namelist()}
    kind = "application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"
    files["[Content_Types].xml"] = files["[Content_Types].xml"].replace(
        b"</Types>", f'<Override PartName="/xl/sharedStrings.xml" ContentType="{kind}"/></Types>'.encode()
    )
    strings = [f"<{p}si><{p}t>é &amp; 1</{p}t></{p}si>", f"<{p}si/>", f"<{p}si><{p}t>x_x000D_</{p}t></{p}si>"]
    strings += [f"<{p}si><{p}r><{p}t>one</{p}t></{p}r><{p}r><{p}t> two</{p}t></{p}r></{p}si>", "<!-- none -->"]
    content = "".join(rng.choices(strings, k=rng.choice([4, 10])))
    files["xl/sharedStrings.xml"] = f'<{p}sst xmlns{":x" if p else ""}="{NS}" count="9">{content}</{p}sst>'.encode()
    files["xl/worksheets/sheet1.xml"] = sheet_xml(rng, p)
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as archive:
        for name, data in files.items():
            archive.writestr(name, data)
    return out.getvalue()
