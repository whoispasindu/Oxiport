# oxiport-xlsxwriter

A drop-in replacement for [XlsxWriter](https://github.com/jmcnamara/XlsxWriter), which writes Excel files, with its cells
and rows in Rust. It has the same classes and methods, and its files have the same content.

The [website](https://oxiport.whoispasindu.workers.dev/tools/xlsxwriter/) shows every benchmark and the main differences.

```sh
pip install oxiport-xlsxwriter
```

```diff
-import xlsxwriter
+import oxiport_xlsxwriter as xlsxwriter
```

```python
workbook = xlsxwriter.Workbook("sales.xlsx")
sheet = workbook.add_worksheet()
sheet.write_row("A1", ["Month", "Sales"], workbook.add_format({"bold": True}))
for row in range(1, 100_000):
    sheet.write(row, 0, "January")
    sheet.write(row, 1, row * 1.5)
workbook.close()
```

## Speed

| Operation | xlsxwriter | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `write_row`, 5,000 rows of 8 cells | 107 ms | 19.3 ms | 5.6x |
| `write_formula` and `write` with names such as `"A1"` | 59 ms | 12.4 ms | 4.8x |
| `write`, 5,000 rows of 5 cells | 81.8 ms | 28.9 ms | 2.8x |
| `write_number`, 25,000 cells | 64.1 ms | 26.3 ms | 2.4x |
| `write_string`, 25,000 different texts | 104 ms | 44.6 ms | 2.3x |
| Rows with heights and formats, and `autofit` | 63.4 ms | 29.9 ms | 2.1x |
| `write` with `constant_memory`, 5,000 rows | 111 ms | 53.9 ms | 2.1x |
| A small file with a chart | 1.04 ms | 1.03 ms | 1x |
| Start Python and import it | 281 ms | 285 ms | 0.99x |

About a quarter of the time that is left goes into compressing the file, which both libraries leave to Python's `zlib`.

## What runs in Rust

- `write`, `write_number`, `write_string`, `write_formula`, `write_blank`, `write_boolean`, `write_datetime`, `write_row` and
  `write_column`, also with names such as `"A1"`
- the XML of rows, cells and shared strings, also with `constant_memory`
- the widths for `autofit`

Everything else, such as formats, charts, images and tables, is the original Python code.

pandas and other packages import `xlsxwriter`. To use them, let that name stand for the port before you import them:

```python
import importlib, pkgutil, sys
import oxiport_xlsxwriter

sys.modules["xlsxwriter"] = oxiport_xlsxwriter
for found in pkgutil.iter_modules(oxiport_xlsxwriter.__path__, "oxiport_xlsxwriter."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
```

## Compatibility

All 1,915 upstream tests of XlsxWriter 3.3.7 also pass here, unmodified. Most of them compare with files that Excel made.
Random workbooks are also compared with the original on every change, byte for byte.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/xlsxwriter/COMPAT.md) lists the known differences.

Wheels support CPython 3.9 and newer.

## Credits and license

The API and the Python code come from [XlsxWriter](https://github.com/jmcnamara/XlsxWriter) by John McNamara.

Released under the BSD 2-Clause license, the same as the original. The notices of the Rust crates inside the compiled files
are in `THIRD-PARTY-LICENSES.txt`.
