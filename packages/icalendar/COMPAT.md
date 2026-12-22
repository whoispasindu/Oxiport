# Compatibility with icalendar 7.3.3

Everything in `icalendar` 7.3.3 is supported. Ordinary reading and writing run in Rust; everything else uses the
original Python code. `tests/upstream/` holds the upstream test suite, and `tests/conftest.py` points
`import icalendar` at `oxiport_icalendar` while running those tests. Three upstream files are not run, because they check
the upstream repository and not the library: `test_funding_json.py`, `test_generate_windows_to_olson_mapping.py` and
`test_with_doctest.py` (`tests/test_docstrings.py` runs the docstring examples instead).

## Known differences

- **Module and class names.** The package lives under `oxiport_icalendar`, so class names and module paths start with
  `oxiport_icalendar`. `isinstance` checks against classes from the real `icalendar` package do not match, and pickles
  made by the real `icalendar` package do not match.
- **Version.** `__version__` is `"7.3.3"`, as in the original and in `DEFAULT_PRODID`. `__oxiport_version__` is the
  version of the port.
- **Command line tool.** The installed script is `oxiport-icalendar` (calling `oxiport_icalendar.cli:main`).
- **Windows newlines in parameters.** On Windows the original `icalendar` decodes `^n` in a parameter value as
  `os.linesep` (`\r\n`). This port does the same, so nine upstream tests fail there for both libraries.
  `tests/conftest.py` marks those expected failures on Windows.

## Monkeypatching

The library notices when a program replaces its functions, settings or methods, on a class or on a single object, or
changes the entries of `vRecur.types`. It then uses the original Python code, which is slower but gives the same result.

`tests/test_programs.py` runs programs that change the library with the original and with the port, and compares what
they print.

## Slower paths

These give the same results using the original Python code:

- `FREEBUSY` and `END:VTIMEZONE` lines while reading
- strict `Contentline` parsing (`strict=True`)
- content lines with `\`, `%`, `^`, ASCII control characters, or spaces around `;` or `=` in the parameter section
- custom `Component.types_factory` instances or custom value types
- `Component` subclasses that override `add`, `__setitem__`, `__contains__`, `__getitem__`, `add_component`,
  `content_line`, `content_lines`, `property_items`, `sorted_keys`, or `keys`
- components nested more than 10,000 deep when writing
- values that start with a byte-order mark (`\ufeff`) or contain a newline when writing (handled by
  `Contentline.from_parts`)
- replaced methods or settings (see Monkeypatching)
- operations other than reading and writing, such as `walk`, `start`, `end`, alarms, and jCal conversion
- everything in all interpreters but the first that uses the library, in programs with subinterpreters such as
  `mod_wsgi`, because they cannot share the compiled part
