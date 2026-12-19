# Compatibility with Pyphen 0.19.0

17 of 17 upstream tests pass. `tests/upstream/` is an unmodified copy of the `tests/` folder at tag
[0.19.0](https://github.com/Kozea/Pyphen/tree/0.19.0/tests), plus a `conftest.py` that points `import pyphen` at the
port. `tests/pyphen/` holds the one dictionary those tests open by its path.

## Known differences

- **Version.** `VERSION` and `__version__` describe the port. `__upstream_version__` is the version it matches.
- **Python.** The port also runs on Python 3.9 and 3.10. Pyphen 0.19.0 needs 3.11.
- **Leftover names.** The original's loop variables `name`, `path` and `short_name` are not in the module.
- **`HyphDict.patterns`.** This dictionary is built when you first read it. It is a property, so `vars()` of a `HyphDict`
  shows other names and `del` does not work. `copy.copy()` makes a separate dictionary instead of sharing it.
- **Replaced helpers.** Assigning your own `parse`, `parse_hex`, `ignored`, `AlternativeParser` or `DataInt` in the module
  has no effect on files and words that Rust handles.

## Slower paths

These give the same results using the original Python code, so they are not faster:

- new words after you read or replace `HyphDict.patterns`, because you could change it
- new words on an unpickled or copied `HyphDict`
- loading dictionary files with unusual content, such as digits that are not ASCII or patterns made to collide in a hash
  table

Words you already looked up take about the same time as in the original, because both return them from a cache.
