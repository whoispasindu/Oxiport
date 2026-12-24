# Compatibility with markdown-it-py 4.4.0

`tests/upstream/` is an unmodified copy of the tests in the 4.4.0 release, and `tests/conftest.py` points
`import markdown_it` at the port. They pass, apart from `test_packaging`, which builds and inspects the original's own
package and is not run.
On Windows, `tests/conftest.py` gives the original's time tests a more exact clock, because processor time comes in steps
of 15 ms there and some of those tests fail with the original too.

Classes, functions, arguments, HTML, tokens, `env` and exceptions match `markdown-it-py` 4.4.0.

## Known differences

- **Version.** `__version__` is the version of the original, `4.4.0`, because programs and plugins ask for it.
  `__oxiport_version__` is the version of the port.
- **Command.** The command is called `oxiport-markdown-it`, so that both libraries can be installed together.
- **Plugins from other packages.** They import `markdown_it`, which is the original. The README shows how to let that
  name stand for the port.
- **Monkeypatching.** The library notices when a program replaces something in its classes and modules, or in `mdurl`,
  and then does what the original does. It does not notice changes to the standard library.
- **Interrupting.** Ctrl+C in a long call stops it. `env` then has no references yet, while the original may have
  written some of them.

## Slower paths

These give the same results using the original Python code for a part of the work or all of it:

- `linkify` switched on together with its rules, as in the `gfm-like` preset
- parser rules of your own, a changed `validateLink` or `normalizeLink`, `add_terminator_char`, and subclasses of
  `MarkdownIt`
- a `highlight` function, render rules of your own, subclasses of `RendererHTML` and a `langPrefix` that is not ASCII:
  Rust parses, and Python writes the HTML
- nesting deeper than 100 levels, and calls with little of Python's stack left
- text with half of a surrogate pair
- `DEBUG` logging for the block rules, which the original writes to
- interpreters other than the first that uses the library, in programs with subinterpreters such as `mod_wsgi`
