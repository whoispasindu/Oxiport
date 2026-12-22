# Compatibility with ftfy 6.3.1

All upstream tests of `ftfy` 6.3.1 give the same results here, unmodified: 336 pass, and the 10 that upstream marks as
known failures fail here too. `tests/upstream/` is an unmodified copy of the tests in the 6.3.1 release.
`tests/conftest.py` points `import ftfy` and the `ftfy` command at the port. Functions, arguments, results, explanations,
warnings and error messages match `ftfy` 6.3.1.

## Known differences

- **Version.** `__version__` is the version of the original. `__oxiport_version__` is the version of the port.
- **Command.** The command is called `oxiport-ftfy`, so that both packages can be installed.
- **Codecs.** `utf-8-variants` and the `sloppy-` encodings have the same names as in the original. If a program imports
  both libraries, Python uses the codecs of the one that it imported first. They give the same results.
- **Monkeypatching.** The library notices when a program replaces its functions, classes or patterns, or changes its
  tables or the defaults of `TextFixerConfig`, and then does what the original does. It does not notice changes that go
  around normal assignment, such as `vars(module)["name"] = value`, or new methods in the decoder classes of
  `bad_codecs.utf8_variants`.
- **Other threads.** Other Python threads get their turn regularly, but less often than with the original.

`tests/test_differential.py` compares random garbled text, options and bytes with the original, and every character.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed, or up to a third
slower when many lines need it:

- text with half of a surrogate pair, and objects of your own `str` classes
- `TextFixerConfig` with values of other types than usual, such as `1` instead of `True`
- decoding `utf-8-variants` with other error handlers than `strict`, or piece by piece
- everything, while a program has a part of the library replaced, and in all interpreters but the first that uses the
  library, in programs with subinterpreters such as `mod_wsgi`

`explain_unicode`, `apply_plan` and the functions in `fixes` that fix a single thing are the original Python code, except
`unescape_html` and `decode_inconsistent_utf8`.
