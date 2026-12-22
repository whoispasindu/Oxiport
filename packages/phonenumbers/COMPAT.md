# Compatibility with phonenumbers 9.0.46

All 329 upstream tests of `phonenumbers` 9.0.46 also pass here, unmodified. `tests/upstream/` is an unmodified copy of
the `tests/` folder of the 9.0.46 release with its two scripts that run the tests. `tests/conftest.py` points
`import phonenumbers` at the port. Public functions, classes, signatures, exceptions, error messages, metadata and
results match `phonenumbers` 9.0.46.

## Known differences

- **Version.** `__version__` is `"9.0.46"`, as in the original. `__oxiport_version__` is the version of the port.
- **Hidden changes.** The library notices when a program replaces its functions, constants, classes, methods, metadata
  or descriptions, and then does what the original does. It does not notice changes that go around normal assignment,
  such as `vars(module)["name"] = value` or `object.__setattr__(metadata, ...)`, and changes inside its private
  constants, such as `phonenumberutil._ALPHA_MAPPINGS["A"] = "3"`.

`tests/test_changes.py` runs such programs with the original and with the port, and compares what they print.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- `AsYouTypeFormatter`, `format_by_pattern`, and the parts of the rarer formatting functions around their calls to
  `format_number`, `number_type` and the like
- `parse` with `numobj`, and text with lone surrogates or of a subclass of `str`
- numbers whose fields have unusual values, such as a missing country code or a national number over 2^64
- formatting a number whose national number is 0
- text that starts with a plus sign but has no known country code
- everything in all interpreters but the first that uses the library, in programs with subinterpreters such as
  `mod_wsgi`, because they cannot share the compiled part
- everything, for as long as a program has a function, constant or method of the library replaced
