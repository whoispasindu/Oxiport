# Compatibility with Markdown 3.11.5

All 1,355 upstream tests of `Markdown` 3.11.5 also pass here, unmodified, apart from five that the original leaves out
itself. `tests/upstream/tests/` is an unmodified copy of the tests in the 3.11.5 release, and `tests/upstream/conftest.py`
points `import markdown` at the port. 62 of them compare the colours of code with Pygments 2.20.0. Set `PYGMENTS_VERSION`
to `2.20.0` and install that version to run those too.

Functions, classes, arguments, HTML, exceptions and what a `Markdown` object remembers match `Markdown` 3.11.5.

## Known differences

- **Version.** `__version__` is the version of the original, `3.11.5`, because programs and extensions ask for it.
  `__oxiport_version__` is the version of the port.
- **Command.** The command is called `oxiport-markdown`, so that both libraries can be installed together.
- **Extensions from other packages.** They import `markdown`, which is the original. The README shows how to let that name
  stand for the port. Names such as `"extra"` and `"markdown.extensions.extra"` always mean the extension in this package.
- **Very long runs of `*`.** The original fails with a `RecursionError` when thousands of emphasis marks are inside each
  other. The port returns the HTML.
- **Tracing and monkeypatching.** The library notices when a program replaces something in its classes and modules or
  changes a list in them, and then does what the original does. It does not notice changes to the standard library, such as
  another `re.sub` or `html.unescape`.
- **Attributes for work in progress.** Processors keep some notes while they work, such as `border` and `separator` of
  the table processor, `offset` of the one for repeated footnotes, `RE` of the one for abbreviations and `ancestors` of
  the one for inline patterns. Rust does not need these, so they are not set after a conversion.
- **Errors in the middle.** If Pygments raises an error or Ctrl+C stops it, the error is the same, but `md.lines` and the
  stored HTML can be those from before the conversion. `md.reset()` brings both libraries back to the same state.
- **Reused objects.** `markdown.markdown()` keeps up to four hidden `Markdown` objects for each set of simple options that
  a program uses more than once. An extension's `extendMarkdown` therefore runs less often. This is only so for the
  extensions in this package.

`tests/test_differential.py` compares random documents, options, changed objects and changed classes with the original.

## Slower paths

These give the same results using the original Python code for a part of the work or all of it:

- `legacy_attrs`, `meta`, `smarty` and `wikilinks`: only the step of the extension runs in Python, and what comes after it.
  The step of `meta` comes first, and Rust goes on after it
- your own extensions, and processors that you add, replace or change: Rust does the steps before them
- a `slugify` function of your own for `toc`: the parsing still runs in Rust
- code that Pygments colours: Pygments itself is Python. With a formatter class of your own, or other options that are
  objects, the original code also does the step around it
- a `serializer` of your own, and an `output_format` that was set without `set_output_format`
- unusual HTML, such as tags that never end, broken declarations and `markdown="1"` inside such HTML
- documents converted one after the other without `reset()` when footnotes are left from the one before
- text with half of a surrogate pair, lists, quotes and tags that are more than about 40 levels deep, and a `tab_length`
  over 32
- calls with fewer than about 400 levels left on Python's stack

Everything runs in the original Python code in all interpreters but the first that uses the library, in programs with
subinterpreters such as `mod_wsgi`.
