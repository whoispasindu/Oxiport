# oxiport-tabulate

A drop-in replacement for [tabulate](https://github.com/astanin/python-tabulate) with its core written in Rust. It has
the same functions, classes, arguments, error messages and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/tabulate/) shows every benchmark and the main differences.

```sh
pip install oxiport-tabulate
```

```diff
-from tabulate import tabulate
+from oxiport_tabulate import tabulate
```

```python
rows = [["spam", 41.9999], ["eggs", 451]]
print(tabulate(rows, headers=["item", "price"], tablefmt="github"))
```

The command-line tool is `oxiport-tabulate` or `python -m oxiport_tabulate`. For wide characters such as Chinese or
Japanese, install `oxiport-tabulate[widechars]`, as with the original.

## Speed

| Operation | tabulate | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Draw a table with 3 rows | 0.0791 ms | 0.0055 ms | 14x |
| Draw a table with 100 rows | 1.65 ms | 0.0635 ms | 25x |
| Draw a table with 1,000 rows | 16 ms | 0.573 ms | 27x |
| 1,000 rows as a grid | 16.7 ms | 0.67 ms | 24x |
| 1,000 rows as GitHub Markdown | 15.8 ms | 0.581 ms | 27x |
| 1,000 rows as HTML | 18.2 ms | 0.677 ms | 26x |
| 1,000 rows as LaTeX | 19.8 ms | 0.792 ms | 24x |
| 1,000 rows in the pretty format | 7.98 ms | 0.898 ms | 8x |
| 1,000 rows given as dictionaries | 16.2 ms | 0.733 ms | 22x |
| 1,000 rows from a generator | 16.1 ms | 0.908 ms | 17x |
| 1,000 rows with colors | 16.4 ms | 0.434 ms | 37x |
| Wrap the texts of 200 rows | 11.2 ms | 0.549 ms | 20x |
| Format made of Python functions, 100 rows | 1.63 ms | 1.66 ms | 1x |
| Start Python and import the library | 245 ms | 148 ms | 1.7x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, tabulate 0.10.0, on Dec 22, 2026. Run `pytest bench` to
measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of two runs. Starting
Python alone takes about 50 ms. The rows have 4 columns, and `wcwidth` was not installed.

Some unusual input goes through the original Python code at about its speed. COMPAT.md lists those cases.

## Compatibility

All 318 upstream tests of tabulate 0.10.0 that run also pass here, unmodified. Random tables with random options are also
compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/tabulate/COMPAT.md) lists the known differences.

Wheels support CPython 3.10 and newer.

## Credits and license

The API and the Python code come from [tabulate](https://github.com/astanin/python-tabulate) by Sergey Astanin and
contributors.

Released under the MIT license, the same as the original. The notices of the Rust crates inside the compiled files are in
`THIRD-PARTY-LICENSES.txt`.
