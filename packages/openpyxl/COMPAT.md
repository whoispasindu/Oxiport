# Compatibility with openpyxl 3.1.5

The upstream tests of `openpyxl` 3.1.5 in `tests/upstream/` give the same results here, unmodified. `tests/conftest.py` points
`import openpyxl` at the port. The 4 `test_iterparse` tests fail with the original too when `lxml` is installed, because they
give it a file where it wants text, so `tests/conftest.py` expects that.

Classes, methods, arguments, results and exceptions match `openpyxl` 3.1.5, and every file inside an `.xlsx` is the same, byte
for byte.

## Known differences

- **Version.** `__version__` is the version of the original, `3.1.5`. `__oxiport_version__` is the version of the port.
- **Programs from other packages.** pandas and others import `openpyxl`, which is the original. The README shows how to let
  that name stand for the port.
- **Reading the file.** The port reads a sheet in larger pieces than the original. Only a program that gives it a file object
  of its own could see that.
- **Monkeypatching.** The library notices when a program replaces the methods, functions and constants that it uses itself,
  also in a subclass, and then does what the original does. It does not notice a new `__code__` of a function, or changes to
  Python itself.

`tests/test_differential.py` compares random workbooks and random, partly broken XML with the original.

## Slower paths

These give the same results using the original Python code.

When reading:

- rows with rich text (if asked for), comments inside the XML, namespaces of their own, or attributes that Excel does not write
- texts with carriage returns in the XML, and files that are not UTF-8
- shared, array and data table formulas are only partly faster
- a sheet with broken XML is read again from its start, so that the error is the same

When writing:

- cells with a comment, a link or rich text
- numbers from numpy, `Decimal`, and subclasses of `str`, `int` and `datetime`
- dates in a workbook with `iso_dates`

Subclasses of the classes that read and write sheets, and sheets whose `_cells` is not a plain `dict`, also use the original
code. So does everything in all interpreters but the first that uses the library, in programs with subinterpreters such as
`mod_wsgi`.
