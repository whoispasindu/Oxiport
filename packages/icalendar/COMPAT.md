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
- **Version.** `__version__` stays `"7.3.3"` because it is written into `DEFAULT_PRODID`
  (`-//collective//icalendar//7.3.3//EN`). The `oxiport-icalendar` package version from `importlib.metadata` is
  `"0.1.0"`.
- **Command line tool.** The installed script is `oxiport-icalendar` (calling `oxiport_icalendar.cli:main`).
- **Windows newlines in parameters.** On Windows the original `icalendar` decodes `^n` in a parameter value as
  `os.linesep` (`\r\n`). This port does the same, so nine upstream tests fail there for both libraries.
  `tests/conftest.py` marks those expected failures on Windows.

## Monkeypatching

Before using the Rust core, the port checks that the methods and settings it stands in for are unchanged on the value
classes, `Parameters`, `Contentline`, `CaselessDict` and the time zone provider. If you replace or add one, the port uses
the original Python code, which is slower but gives the same result. Two kinds of change are not noticed:

- a method replaced on a single object instead of on its class (for example `event.sorted_keys = ...`)
- entries changed inside `vRecur.types`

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
