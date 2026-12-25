# Compatibility with linkify-it-py 2.2.3

The upstream tests of `linkify-it-py` 2.2.3 also pass here, unmodified. `tests/upstream/` is a copy of the tests in the
2.2.3 release, and `tests/conftest.py` points `import linkify_it` at the port for them. The tests in
`test_upstream_parity.py` compare the original with the JavaScript library and need Node.js; they are skipped.
On Intel Macs, `test_should_not_hang_on_custom_schema_tail_scans` gets 60 seconds instead of 10. It measures Python's own
`re` with the pattern of a custom schema, which takes the original just as long.

Classes, methods, arguments, results and exceptions match `linkify-it-py` 2.2.3, and so do the attributes of
`LinkifyIt` and `Match` objects, with the patterns in `linkify.re`.

## Known differences

- **Module name.** Classes belong to `oxiport_linkify_it`, so the `repr` of a `Match` starts with
  `oxiport_linkify_it.main.Match`. The upstream test of that `repr` gets the original's module name from
  `tests/conftest.py`.
- **Version.** `__version__` is the version of the original, `2.2.3`. `__oxiport_version__` is the version of the port.
- **Programs from other packages.** `markdown-it-py` imports `linkify_it`, which is the original. The README shows how to
  let that name stand for the port.
- **Monkeypatching.** The library notices when a program replaces or adds a function, class or constant in `main.py` or
  on `LinkifyIt`, `Match` or `_Candidate`, or replaces `re.search`, `re.finditer`, `re.match` or `re.compile`. It then
  does what the original does. It does not notice other changes inside the `re` module, or a replaced function of Python
  itself in `builtins`.
- **Equal strings.** `LinkifyIt` objects share equal pattern strings in `linkify.re`, where the original builds new ones
  for every object. Only `is`, `id()` and the bytes of a pickle of those strings show it.
- **Time.** `test` reads the whole text before it searches, so for a long text with a link at the very start it takes a
  few milliseconds where the original takes less.

`tests/test_differential.py` compares random texts with the original.

## Slower paths

These give the same results using the original Python code:

- schemas with your own `validate` function, pattern or string, if the text has their prefix
- subclasses of `LinkifyIt`, objects with new attributes, and changed entries of `linkify.re`
- TLD lists with entries that are more than letters, digits, `-` and `_`, or letters outside ASCII, Cyrillic, Hebrew,
  Arabic, Devanagari, Thai, Japanese, Chinese or Korean
- schema names outside ASCII, or all schemas disabled
- options that are not `True`, `False` or `None`
- text that is a subclass of `str`, or with half of a surrogate pair

Everything runs in the original Python code in all interpreters but the first that uses the library, in programs with
subinterpreters such as `mod_wsgi`.
