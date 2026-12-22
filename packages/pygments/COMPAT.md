# Compatibility with Pygments 2.21.0

All 5,329 passing upstream tests of Pygments 2.21.0 also pass here, unmodified. Another 8 pass when Pillow is installed,
and 8 are skipped for the original too. `tests/upstream/` is an unmodified copy of the `tests/` folder of the 2.21.0
release, without `examplefiles/`, which CI fetches from the original's repository because it has 38 MB. The checks in
`contrast/` are left out: they need another package and only measure the colors of the styles, which are the original
ones. `tests/conftest.py` points `import pygments` at the port. Lexers, formatters, styles, filters, signatures,
exceptions, error messages, tokens and outputs match Pygments 2.21.0.

## Known differences

- **Version.** `__version__` describes the port. `__upstream_version__` is `"2.21.0"`, the version it matches.
- **Command.** The command-line tool is `oxiport-pygmentize` or `python -m oxiport_pygments`.
- **Other tools.** Sphinx, Rich, IPython and others import `pygments` themselves and keep using the original. Token
  types of the two packages are different objects, so do not mix lexers of one with filters or formatters of the other.
  Plugins from the entry points `pygments.lexers`, `pygments.formatters`, `pygments.styles` and `pygments.filters` are
  found, but they are written for the original. For example, the LaTeX formatter cannot format their tokens.
- **Token iterators.** `get_tokens_unprocessed` returns a `Tokens` object instead of a generator. It has `close`, but
  not `send` and `throw`. The same goes for `_format_lines` of the HTML formatter. Errors for wrong arguments can come
  at the call instead of at the first token.
- **Reading ahead.** Tokens are found in batches of 64 to 4096. Your own functions in rules still run in order and only
  when you reach their token. A `LexerContext` that you pass in is up to date while such a function runs and at the end,
  not after every token.
- **Changes during a run.** Rules that a function adds to `_tokens` count from the next text on. So do changes to
  `span_element_openers` or `style_string` for token types that were already written.
- **Monkeypatching.** Replacing a method of a lexer or formatter works as before. Replacing a helper function inside a
  module, such as `formatters.html._escape` or `formatters.terminal.ansiformat`, is not noticed.
- **Odd contexts.** If a function replaces `ctx.stack` with a tuple and its rule then pops a state, the error can come one
  step earlier. Changes to a `LexerContext` between two tokens, outside of such a function, are not noticed.
- **Terminal output to `StringIO`** is written at the end in one piece.
- **Subinterpreters.** The compiled part does not load in subinterpreters, such as those that `mod_wsgi` can use. This is
  a limit of PyO3.
- **Python 3.9 to 3.11.** `re` in some of these versions can report a group that ends before it starts, for patterns
  such as `(a|b)*?c`. The port reports what newer versions do.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- lexers without rules or with a loop of their own, such as Delphi, and Python functions inside rules
- formatters other than HTML and terminal, `tagsfile`, terminal output with `linenos` or to a file that is not a
  `StringIO`, and formatters with their own `_translate_parts`, `_get_color` or `_format_lines`
- `guess_lexer`, filters, `DelegatingLexer` (its two lexers run in Rust) and `regex_opt`
- patterns with conditional groups `(?(1)a|b)`, lone surrogates, very large counts or deep nesting, and texts with lone
  surrogates. 12 of the 41,046 rules of the built-in lexers are such patterns.
- a match that needs more than about a million steps back
- functions in rules that call their lexer again more than 16 levels deep
