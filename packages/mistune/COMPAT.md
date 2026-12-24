# Compatibility with mistune 3.4.0

All 1,324 upstream tests of `mistune` 3.4.0 also pass here, unmodified. `tests/upstream/tests/` is an unmodified copy of
the tests in the 3.4.0 release, and `tests/upstream/conftest.py` points `import mistune` at the port. One test reads the
`pyproject.toml` of the original, so a copy of that file is there too.

Functions, classes, arguments, HTML, tokens, states and exceptions match `mistune` 3.4.0.

## Known differences

- **Version.** `__version__` is the version of the original, `3.4.0`, because programs and plugins ask for it.
  `__oxiport_version__` is the version of the port.
- **Command.** The command is called `oxiport-mistune`, so that both libraries can be installed together.
- **Plugins from other packages.** They import `mistune`, which is the original. The README shows how to let that name
  stand for the port. Names such as `"table"` and `"mistune.plugins.table.table"` always mean the plugin in this package.
- **Monkeypatching.** The library notices when a program replaces something in its classes and modules or changes a list
  in them, and then does what the original does. It does not notice changes to the standard library, such as another
  `re.compile` or `html.escape`.
- **Changes made by a renderer while it works.** When a method of your renderer changes the options of the renderer, the
  next token already follows them, as in the original. When it replaces methods, rules or parts of the library, this
  counts from the next block at the top level of the document, not from the next token.
- **Private attributes.** Parsers keep compiled patterns in private dictionaries. The port does not need most of them, and
  has one entry of its own there, called `oxiport`.

`tests/test_differential.py` compares random documents, options, renderers and changed objects with the original.

## Slower paths

These give the same results using the original Python code for a part of the work or all of it:

- directives, and rules, hooks and parser methods of your own
- a `heading_id` function of your own for `add_toc_hook`
- renderers that are not subclasses of `HTMLRenderer` or `MarkdownRenderer`, subclasses of `RSTRenderer`, and
  `RSTRenderer` with `footnotes` or `abbr`
- renderers that replace `render_token`, `render_tokens`, `__call__` or `register`
- `MarkdownRenderer` and `RSTRenderer`: Rust parses, and Python writes the result
- the first text of a new `Markdown` object if it has fewer than 400 characters
- a `BlockState` that was already used, or has more than links in it
- text with half of a surrogate pair, and a `max_nested_level` over 50
- more than 64 blocks inside each other, or quotes and lists that end each other that often without a blank line
- calls with fewer than about 400 levels left on Python's stack

Everything runs in the original Python code in all interpreters but the first that uses the library, in programs with
subinterpreters such as `mod_wsgi`.
