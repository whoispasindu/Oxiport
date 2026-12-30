# oxiport-prettytable

A Rust-powered drop-in replacement for [prettytable](https://github.com/prettytable/prettytable). It formats tables
as plain text, Markdown, HTML, CSV, LaTeX and MediaWiki markup.

The [website](https://oxiport.whoispasindu.workers.dev/tools/prettytable/) shows every benchmark and the main differences.

```sh
pip install oxiport-prettytable
```

```diff
-from prettytable import PrettyTable
+from oxiport_prettytable import PrettyTable
```

```python
table = PrettyTable(["City", "Area", "Population"])
table.add_row(["Adelaide", 1295, 1158259])
table.add_row(["Brisbane", 5905, 1857594])
print(table)
```

## Speed

| Operation | prettytable | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `get_string`, 1,000 rows | 17.2 ms | 0.571 ms | 30x |
| `get_string`, 1,000 rows (Markdown) | 17.3 ms | 0.572 ms | 30x |
| `get_string` with a title, 1,000 rows | 16.9 ms | 0.574 ms | 29x |
| `print(table)`, 1,000 rows | 16.7 ms | 0.583 ms | 28x |
| `get_string`, 50 rows | 0.87 ms | 0.0425 ms | 20x |
| `get_string` with sorting, 1,000 rows | 17.4 ms | 0.852 ms | 20x |
| `get_string`, 200 rows with Japanese text | 3.52 ms | 0.508 ms | 6.9x |
| `get_latex_string`, 1,000 rows | 2.35 ms | 0.476 ms | 4.9x |
| `get_html_string`, 1,000 rows | 3.88 ms | 0.827 ms | 4.6x |
| `get_csv_string`, 1,000 rows | 2.22 ms | 0.49 ms | 4.5x |
| `get_mediawiki_string`, 1,000 rows | 1.98 ms | 0.477 ms | 4.1x |
| `get_string`, 3 rows | 0.0525 ms | 0.0164 ms | 3.2x |
| `add_rows`, 1,000 rows | 0.216 ms | 0.1 ms | 2.1x |
| `get_string` with wrapped cells, 1,000 rows | 56.7 ms | 28.5 ms | 1.9x |
| `get_html_string`, 3 rows | 0.0214 ms | 0.0143 ms | 1.4x |
| `get_csv_string`, 3 rows | 0.0134 ms | 0.0112 ms | 1.1x |
| `add_rows`, 3 rows | 0.0197 ms | 0.0198 ms | 0.99x |
| `add_row` 1,000 times | 0.209 ms | 0.211 ms | 0.99x |
| `from_csv`, 1,000 rows | 1.64 ms | 1.65 ms | 0.99x |
| `ColorTable.get_string`, 50 rows | 0.867 ms | 0.891 ms | 0.97x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. Single `add_row` calls,
`from_csv` and `ColorTable` use the original's code and run at its speed. Wrapped cells still wait for `wcwidth`.

## What runs in Rust

- `get_string` formats values, measures column widths and renders tables. Printing, pagination and sorted or sliced
  tables use the same renderer.
- HTML, CSV, LaTeX and MediaWiki render their data rows in Rust. Python builds the opening markup or CSV header.
- `add_rows` copies and appends lists or tuples of uniform rows to tables with field names.

Rust handles ordinary cell values such as strings, integers, floats, booleans and `None`. It measures printable ASCII
directly. Unicode, terminal escape sequences and wrapped lines still use `wcwidth`. Python handles parsing, option
validation, sorting, filtering, subclasses and custom formatters.

Other packages import `prettytable` itself. To let them use the port, give the port that name before you import them:

```python
import sys
import oxiport_prettytable

sys.modules["prettytable"] = oxiport_prettytable
```

## Compatibility

The upstream tests of prettytable 3.19.0 are included unmodified under `tests/upstream/`. Random tables and options are
also compared with the original.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/prettytable/COMPAT.md) lists the known
differences.

Wheels support CPython 3.11 and newer, like the original.

## Credits and license

The API, the Python code and the tests come from [prettytable](https://github.com/prettytable/prettytable) by Luke
Maurits, Hugo van Kemenade and contributors.

Released under the BSD-3-Clause license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
