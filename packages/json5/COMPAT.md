# Compatibility with json5 0.17.3

All 79 upstream tests of `json5` 0.17.3 pass unmodified. `tests/upstream/` is an unmodified copy of the `tests/` folder
at tag [v0.17.3](https://github.com/dpranke/pyjson5/tree/v0.17.3/tests), plus a `conftest.py` that points `import json5`
at the port. Public functions, classes, signatures, exceptions, error messages, error positions and outputs match
`json5` 0.17.3.

## Known differences

- **Version.** `__version__` and `VERSION` describe the port. `__upstream_version__` is `"0.17.3"`, the version it
  matches.
- **Nesting depth.** Documents nested up to 200 deep can be read by the port, while the original stops with
  `RecursionError` at about 60. Deeper documents run the original Python code and stop the same way.
- **Monkeypatching.** Replacing a method of `JSON5Encoder` is noticed by the next `dumps`, but not by one that is
  already running. Replacing `json5.lib.Parser`, other names in `json5.lib`, or Python's own `int`, `float`, `sorted`
  and `unicodedata.category` is not noticed.
- **Truth of options.** The truth of `strict`, `skipkeys`, the hooks and the other options is checked once when a call
  starts. The original checks it whenever it needs it. This matters only for objects with an unusual `__bool__`.
- **Command.** The command-line tool is `oxiport-json5` or `python -m oxiport_json5`.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- objects other than `str`, `int`, `float`, `bool`, `None`, `dict`, `OrderedDict`, `defaultdict`, `list` and `tuple`,
  including subclasses of these, one by one while the rest is written in Rust
- `JSON5Encoder` subclasses, and calling `JSON5Encoder.encode` directly
- text with lone surrogates, and values nested more than 200 deep
- `indent` above 1000, and `indent`, `separators` or `quote_style` of unusual types

Writing a single number or a very short string takes about one microsecond longer than the original.
