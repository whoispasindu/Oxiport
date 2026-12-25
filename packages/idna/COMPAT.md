# Compatibility with idna 3.22

The upstream tests of `idna` 3.22 also pass here, unmodified. `tests/upstream/` is a copy of the tests in the 3.22
release, and `tests/upstream/conftest.py` points `import idna` at the port.

Functions, signatures, results, exceptions with all their attributes, warnings and messages match `idna` 3.22.

## Known differences

- **Versions.** `__version__` is the version of the original, `3.22`. `__oxiport_version__` is the version of the port.
- **The command.** It is `python -m oxiport_idna` or `oxiport-idna`, and its usage text says so.
- **Both libraries in one program.** Both register the codec `idna2008`, and Python keeps the one that was imported
  first. So `"x".encode("idna2008")` can raise the exception classes of the other library. The classes in
  `oxiport_idna.codec` always are the port's own.
- **Extra name.** `oxiport_idna.core` and `oxiport_idna.uts46data` have one more name, `_fast`.
- **Monkeypatching.** The library notices when a program replaces or adds a name in `core`, replaces a function in
  `intranges`, replaces or changes a table in `idnadata` or `uts46data`, or replaces the functions of `unicodedata`
  that idna uses. It then does what the original does. It does not notice a new `__code__` of a function, a function
  replaced in the module `builtins`, a change to Python's own `punycode` codec, or a function of `unicodedata` that was
  replaced before the first import of the port.
- **Tracing.** Debuggers and profilers do not see the calls that Rust does.
- **Python's stack.** With almost no room left on the stack, the original raises `RecursionError` where the port can
  still give a result.
- **Equal strings.** Two equal strings in results can be one Python object in the original and two here, or the other
  way round. Only `is` and `id()` show it.

## Slower paths

These give the same results using the original Python code:

- every call that raises an exception or warns (`transitional`)
- arguments of other types than `str`, `bytes`, `bytearray` and `bool`, also their subclasses
- text with code points that Unicode 13.0 (Python 3.10) does not have, or about which the Python versions from 3.10 to
  3.15 do not agree
- labels that are not ASCII on a Python with a Unicode version that the tables do not know, such as a later Python
  than 3.15
- `decode(..., display=True)` with a label that it has to pass through
- the first call of `uts46_remap` for text that is not ASCII, which loads the table as in the original

Everything runs in the original Python code in all interpreters but the first that uses the library, in programs with
subinterpreters such as `mod_wsgi`.

The Unicode tables of the Rust code are made by `generate/make.py`. The tables of IDNA and UTS #46 are not copied: the
Rust code reads them from `idnadata.py` and `uts46data.py`.
