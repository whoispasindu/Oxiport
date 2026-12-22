# Compatibility with Pyphen 0.19.0

17 of 17 upstream tests pass. `tests/upstream/` is an unmodified copy of the `tests/` folder at tag
[0.19.0](https://github.com/Kozea/Pyphen/tree/0.19.0/tests), plus a `conftest.py` that points `import pyphen` at the
port. `tests/pyphen/` holds the one dictionary those tests open by its path.

## Known differences

- **Version.** `__version__` and `VERSION` are `"0.19.0"`, as in the original. `__oxiport_version__` is the version of
  the port.
- **Python.** The port also runs on Python 3.9 and 3.10. Pyphen 0.19.0 needs 3.11.

`tests/test_programs.py` runs programs that change the library with the original and with the port, and compares what
they print.

## Slower paths

These give the same results using the original Python code, so they are not faster:

- new words after you read or replace `HyphDict.patterns`, because you could change it
- new words on an unpickled or copied `HyphDict`, and on the one that was copied
- new words while a program has `parse`, `parse_hex`, `ignored`, `AlternativeParser` or `DataInt` replaced
- loading dictionary files with unusual content, such as digits that are not ASCII or patterns made to collide in a hash
  table
- everything in all interpreters but the first that uses the library, in programs with subinterpreters such as
  `mod_wsgi`, because they cannot share the compiled part

Words you already looked up take about the same time as in the original, because both return them from a cache.
