# oxiport-xlrd

A Rust-powered replacement for [xlrd 2.0.2](https://github.com/python-excel/xlrd).
It reads Excel `.xls` workbooks on CPython 3.9 and newer. Like xlrd, it reads the saved results of formulas.
It does not calculate them or read `.xlsx` files.

The [website](https://oxiport.whoispasindu.workers.dev/tools/xlrd/) shows every benchmark and the main differences.

```sh
pip install oxiport-xlrd
```

```diff
-import xlrd
+import oxiport_xlrd as xlrd
```

```python
with xlrd.open_workbook("sales.xls", on_demand=True) as book:
    sheet = book.sheet_by_index(0)
    for row in range(sheet.nrows):
        print(sheet.row_values(row))
```

## Speed

| Operation | xlrd | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Open 20,000 numbers | 10.7 ms | 0.856 ms | 12x |
| Open 20,000 mixed cells | 12.6 ms | 1.19 ms | 10x |
| Open 20,000 cells with formatting and ragged rows | 17.7 ms | 1.66 ms | 10x |
| Open 20,000 distinct strings | 20.9 ms | 2.12 ms | 9.8x |
| Open 1,000 mixed cells | 0.913 ms | 0.273 ms | 3.3x |
| Open 1,000 cells with formatting and ragged rows | 1.29 ms | 0.459 ms | 2.8x |
| Open one cell | 0.196 ms | 0.172 ms | 1.1x |
| `sheet.get_rows()` for 1,000 rows | 5.14 ms | 5.15 ms | 1x |
| `sheet.row_values()` for 1,000 rows | 0.163 ms | 0.165 ms | 0.99x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. Reading rows from an open
sheet uses the original's code and runs at its speed.

## What runs in Rust

Rust reads cell records and the text results of formulas, builds rows and decodes shared strings and BIFF8 format records.
It keeps values in the same Python lists and arrays that xlrd uses. The original Python reader handles
the workbook directory, unusual records and errors. Row access, dates, `dump` and `count_records` use
the original Python code.

The command is `oxiport-runxlrd`. The port installs alongside xlrd. To make a program that imports
`xlrd` use the port, set the module name before importing that program.

```python
import sys
import oxiport_xlrd

sys.modules["xlrd"] = oxiport_xlrd
```

See [COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/xlrd/COMPAT.md)
for test coverage and known differences.

## Credits and license

The API, Python code and command come from xlrd by Stephen John Machin, Lingfo Pty Ltd,
Chris Withers and contributors. The earlier work was based on Andrew Khan's Java version.
This product includes software developed by David Giffin <david@giffin.org>.

`LICENSE` contains both BSD licenses. The Rust crate notices are in `THIRD-PARTY-LICENSES.txt`.
