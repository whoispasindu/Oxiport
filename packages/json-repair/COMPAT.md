# Compatibility with json-repair 0.64.10

All 552 upstream tests of `json-repair` 0.64.10 that test the results of the library also pass here, unmodified.
`tests/upstream/` is an unmodified copy of the tests of that version. `tests/conftest.py` points `src.json_repair` at the
port and leaves out three files: `test_docs_app_schema.py` tests the original's demo website, `test_type_inference.py`
runs mypy on the original, and `test_performance.py` compares times with limits for the author's computer.

Functions, arguments, results, logs, exceptions and messages match `json-repair` 0.64.10.

## Known differences

- **Version.** `__oxiport_version__` is the version of the port. The original has no version attribute.
- **Command.** The command is called `oxiport-json-repair`, so that both libraries can be installed together.
- **Monkeypatching.** The library notices when a program replaces something in its modules and classes or in `json`, or
  changes its lists of constants, and then does what the original does. It does not notice new special methods that a
  program adds to its classes, such as `JSONParser.__setattr__`.
- **Memory.** Repairs need more memory than the original's, about four bytes for each character and up to 100 bytes for
  each value while they run.
- **Files.** After `load` the file is always at its end. With broken JSON that is longer than `chunk_length`, a million
  characters by default, the original can stop reading earlier.

`tests/test_differential.py` compares random damaged JSON, options and files with the original.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- repairs with a `schema`
- valid JSON, which both libraries leave to Python's own fast `json` module
- text with half of a surrogate pair, bytes, and subclasses of `str`
- options that are not `True` or `False`, such as `strict=1`
- very deep nesting, from about 50 to 100 arrays or objects inside each other, and whole numbers of more than 640 digits
- files that are not plain text files or `io.StringIO`, and a `chunk_length` from 2 to 1,023

Options for `json.dumps` other than `ensure_ascii` and `indent` are fine: the repair still runs in Rust, and Python writes
the result.

Everything runs in the original Python code while a program has something in the library replaced, and in all interpreters
but the first that uses the library, in programs with subinterpreters such as `mod_wsgi`.
