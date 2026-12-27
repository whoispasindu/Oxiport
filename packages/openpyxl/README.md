# oxiport-openpyxl

A drop-in replacement for [openpyxl](https://openpyxl.readthedocs.io), which reads and writes Excel files, with the rows and
cells of its sheets in Rust. It has the same classes and methods, and gives the same results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/openpyxl/) shows every benchmark and the main differences.

```sh
pip install oxiport-openpyxl
```

```diff
-from openpyxl import Workbook, load_workbook
+from oxiport_openpyxl import Workbook, load_workbook
```

```python
workbook = Workbook()
workbook.active.append(["name", "score"])
workbook.active.append(["Ada", 10])
workbook.save("scores.xlsx")

workbook = load_workbook("scores.xlsx", read_only=True)
list(workbook.active.iter_rows(values_only=True))
# [('name', 'score'), ('Ada', 10)]
```

## Speed

| Operation | openpyxl | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Read 20,000 values with `read_only` | 69.9 ms | 6.82 ms | 10x |
| Load 5,000 texts | 43.6 ms | 4.92 ms | 8.9x |
| Read 20,000 cells with `read_only` | 76.2 ms | 9.8 ms | 7.8x |
| Load 5,000 formulas | 26.1 ms | 4.51 ms | 5.8x |
| Load 20,000 cells | 83.5 ms | 14.6 ms | 5.7x |
| Write 20,000 cells with `write_only` | 76.6 ms | 24.1 ms | 3.2x |
| Save 20,000 cells | 72.6 ms | 25.5 ms | 2.9x |
| Load 1,000 cells | 5.6 ms | 2.16 ms | 2.6x |
| Save 5,000 cells with styles | 30.8 ms | 14.7 ms | 2.1x |
| `ws.dimensions`, 20,000 cells | 0.93 ms | 0.669 ms | 1.4x |
| Save 1,000 cells | 12.4 ms | 10.4 ms | 1.2x |
| `ws.cell(...)`, 1,000 cells | 1.18 ms | 1.13 ms | 1x |
| `ws.append(...)`, 1,000 cells | 0.829 ms | 0.823 ms | 1x |
| Start Python and load a small file | 604 ms | 611 ms | 0.99x |
| Load 5 sheets of 10 cells | 3.07 ms | 3.12 ms | 0.98x |
| Go over 20,000 loaded cells | 6.53 ms | 6.79 ms | 0.96x |

Both libraries used `lxml` here. A loaded or new workbook is made of the same Python cell objects as before, so work on cells
in memory takes as long as with the original.

## What runs in Rust

- reading the rows and cells of a sheet, also with `read_only` and `data_only`
- reading the shared strings
- writing the rows and cells of a sheet, also with `write_only`
- finding the size of a sheet, such as `max_column` and `dimensions`

Everything else, such as styles, charts, images and tables, is the original Python code. The port uses `lxml` and `defusedxml`
if they are installed, as the original does.

pandas and other packages import `openpyxl`. To use them, let that name stand for the port before you import them:

```python
import importlib, pkgutil, sys
import oxiport_openpyxl

sys.modules["openpyxl"] = oxiport_openpyxl
for found in pkgutil.walk_packages(oxiport_openpyxl.__path__, "oxiport_openpyxl."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
```

## Compatibility

The upstream tests of openpyxl 3.1.5 give the same results here, unmodified: 2,588 pass, and the 4 that fail with the original
when `lxml` is installed fail here too. Random workbooks are also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/openpyxl/COMPAT.md) lists the known differences.

Wheels support CPython 3.9 and newer.

## Credits and license

The API and the Python code come from [openpyxl](https://foss.heptapod.net/openpyxl/openpyxl) by Eric Gazoni, Charlie Clark
and its other authors.

Released under the MIT license, the same as the original. The notices of the Rust crates inside the compiled files are in
`THIRD-PARTY-LICENSES.txt`.
