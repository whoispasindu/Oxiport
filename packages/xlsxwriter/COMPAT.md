# Compatibility with XlsxWriter 3.3.7

All 1,915 upstream tests of `XlsxWriter` 3.3.7 also pass here, unmodified. `tests/upstream/xlsxwriter/test/` is a copy of the
tests on the tag `RELEASE_3.3.7`, and `tests/upstream/conftest.py` points `import xlsxwriter` at the port. The files that the
tests read, 1,044 of them made by Excel, are packed into `files.tar.xz`.

Classes, methods, arguments, results and exceptions match `XlsxWriter` 3.3.7, and every file inside an `.xlsx` is the same,
byte for byte.

## Known differences

- **Version.** `__version__` is the version of the original, `3.3.7`. `__oxiport_version__` is the version of the port.
- **Programs from other packages.** pandas and others import `xlsxwriter`, which is the original. The README shows how to let
  that name stand for the port.
- **Cells of a sheet.** Rust keeps them until a program reads `worksheet.table`, which then is the same dictionary as in the
  original. `vars(worksheet)["table"]` shows the object of the port, and a `copy.copy()` of a sheet only shares the cells
  until one of the two is read or closed.
- **Monkeypatching.** The library notices when a program replaces the methods, functions and constants that it uses itself, also
  in a subclass or on one sheet, and then does what the original does. It does not notice a new `__code__` of a function, or
  changes to Python itself.

`tests/test_differential.py` compares random workbooks with the original.

## Slower paths

These give the same results using the original Python code:

- links, rich strings, array formulas, images in cells, and formulas with functions that need a prefix such as `_xlfn.`
- `NaN` and infinity, and subclasses of `str`, `int` and `datetime`
- arguments by name, such as `write(0, 0, 1, cell_format=bold)`
- sheets with a handler from `add_write_handler`, and everything that is written after the program has read `worksheet.table`
- `strings_to_numbers`
- `autofit` with `constant_memory`, with rich strings or with array formulas

Rows with a height or format of their own are only partly faster.

Everything runs in the original Python code in all interpreters but the first that uses the library, in programs with
subinterpreters such as `mod_wsgi`.
