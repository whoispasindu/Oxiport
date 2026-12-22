# Compatibility with tabulate 0.10.0

All 318 upstream tests of `tabulate` 0.10.0 that run also pass here, unmodified. One more test is switched off by its
authors. `tests/upstream/` is an unmodified copy of the tests in the 0.10.0 release. `tests/conftest.py` points
`import tabulate` at the port. Functions, classes, signatures, exceptions, error messages, warnings and tables match
`tabulate` 0.10.0.

## Known differences

- **Version.** `__version__` is `"0.10.0"`, as in the original. `__oxiport_version__` is the version of the port.
- **Monkeypatching.** The library notices when a program replaces its functions, classes or settings, and then does what
  the original does. It does not notice changes that go around normal assignment, such as
  `vars(module)["name"] = value`.
- **Reading objects.** When a table contains objects of your own classes and Rust finds out late that only Python can
  draw it, `__str__` of these objects is called twice as often as in the original. This happens for a few tables that
  raise an error, and for some with control characters.
- **Command.** The command-line tool is `oxiport-tabulate` or `python -m oxiport_tabulate`.

`tests/test_programs.py` runs programs that change the library with the original and with the port, and compares what
they print. `tests/test_differential.py` compares random tables with random options.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- a `TableFormat` with your own functions for lines or rows
- everything while a program has a function or class of the library replaced
- everything in all interpreters but the first that uses the library, in programs with subinterpreters such as
  `mod_wsgi`, because they cannot share the compiled part
- arguments that make the original raise an error

In these cases Rust draws the table, but asks Python for some of its cells:

- values that are not `str`, `int`, `float`, `bool` or `None`, such as `Decimal`, `date` and NumPy numbers, and whole
  numbers with more than 64 bits
- unusual formats, such as `floatfmt="%"` or `intfmt="x"`
- wrapped texts with escape sequences, or with words that have both a hyphen and a letter outside ASCII

Data other than lists, tuples and dictionaries, such as generators, data frames and named tuples, is read by the original
Python code and then drawn in Rust.
