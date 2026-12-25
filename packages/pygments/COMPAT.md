# Compatibility with Pygments 2.21.1

All 5,431 passing upstream tests of Pygments 2.21.1 also pass here, unmodified. Another 8 pass when Pillow is installed,
and 9 are skipped for the original too. `tests/upstream/` is an unmodified copy of the `tests/` folder of the 2.21.1
release, without `examplefiles/`, which CI fetches from the original's repository because it has 38 MB. The checks in
`contrast/` are left out: they need another package and only measure the colors of the styles, which are the original
ones. `tests/conftest.py` points `import pygments` at the port. Lexers, formatters, styles, filters, signatures,
exceptions, error messages, tokens and outputs match Pygments 2.21.1.

## Known differences

- **Command.** The command-line tool is `oxiport-pygmentize` or `python -m oxiport_pygments`, so that both packages can be
  installed next to each other.
- **Other tools.** Sphinx, Rich, IPython and others import `pygments` themselves and keep using the original. Token
  types of the two packages are different objects, so do not mix lexers of one with filters or formatters of the other.
  Plugins from the entry points `pygments.lexers`, `pygments.formatters`, `pygments.styles` and `pygments.filters` are
  found, but they are written for the original. For example, the LaTeX formatter cannot format their tokens.
- **Hidden changes.** Your own functions, subclasses, contexts and replaced methods or helpers work as in the original,
  also in the middle of a text. Not noticed until the next text are changes that the code reading the tokens makes to the
  private `_tokens` of the lexer, and changes to the private tables of a formatter (`span_element_openers`,
  `style_string`) or to its `colorscheme` for token types that were already written.
- **Python 3.9 to 3.11.** A bug in `re` of these versions can report a group that ends before it starts, for a group that
  is repeated inside of a repeated group. The port reports what newer versions do. In random tests this happened about
  once in a million matches.

`__version__` is `"2.21.1"`, the version that the port matches. `__oxiport_version__` is the version of the port.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- lexers without rules or with a loop of their own, such as Delphi, and Python functions inside rules
- formatters other than HTML and terminal, `tagsfile`, terminal output with `linenos` or to a file that is not a
  `StringIO`, and formatters with their own `_translate_parts`, `_get_color` or `_format_lines`
- `guess_lexer`, filters, `DelegatingLexer` (its two lexers run in Rust) and `regex_opt`
- patterns with conditional groups `(?(1)a|b)`, lone surrogates, very large counts or deep nesting, and texts with lone
  surrogates. 12 of the 41,046 rules of the built-in lexers are such patterns.
- a `LexerContext` that you pass in and keep, because it has to be up to date after every token
- all interpreters but the first that uses the library, in programs with subinterpreters such as `mod_wsgi`, because they
  cannot share the compiled part
- on Python 3.9 to 3.11, patterns with a group inside of `(?!...)` or `(?<!...)`
- a match that needs more than about a million steps back
- words or runs of blanks with thousands of characters in a few lexers, such as Earl Grey and G-code, which read them
  again from every character. Rust needs up to four times as long as the original for these.
- functions in rules that call their lexer again more than 16 levels deep
