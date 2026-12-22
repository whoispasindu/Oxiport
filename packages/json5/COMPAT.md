# Compatibility with json5 0.17.3

All 79 upstream tests of `json5` 0.17.3 pass unmodified. `tests/upstream/` is an unmodified copy of the `tests/` folder
at tag [v0.17.3](https://github.com/dpranke/pyjson5/tree/v0.17.3/tests), plus a `conftest.py` that points `import json5`
at the port. Public functions, classes, signatures, exceptions, error messages, error positions and outputs match
`json5` 0.17.3.

## Known differences

- **Version.** `__version__` and `VERSION` are `"0.17.3"`, as in the original. `__oxiport_version__` is the version of
  the port.
- **Nesting depth.** Documents nested up to 200 deep can be read by the port, while the original stops with
  `RecursionError` at about 60. Deeper documents run the original Python code and stop the same way.
- **Replaced methods.** The library notices when a program replaces its functions, classes or methods, and then does
  what the original does. It does not notice a method that is replaced while `dumps` or `loads` is running, for example
  by a `default` function, or replaced functions of other modules, such as `unicodedata.category`.
- **Command.** The command-line tool is `oxiport-json5` or `python -m oxiport_json5`.

`tests/test_programs.py` runs programs that change the library with the original and with the port, and compares what
they print.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- objects other than `str`, `int`, `float`, `bool`, `None`, `dict`, `OrderedDict`, `defaultdict`, `list` and `tuple`,
  including subclasses of these, one by one while the rest is written in Rust
- `JSON5Encoder` subclasses, and calling `JSON5Encoder.encode` directly
- text with lone surrogates, and values nested more than 200 deep
- `indent` above 1000, and `indent`, `separators` or `quote_style` of unusual types
- options with an unusual `__bool__`, which the original asks again each time
- everything while a program has a function, class or method of `json5.lib` or `json5.parser` replaced
- everything in all interpreters but the first that uses the library, in programs with subinterpreters such as
  `mod_wsgi`, because they cannot share the compiled part

Writing a single number or a very short string takes about one microsecond longer than the original.
