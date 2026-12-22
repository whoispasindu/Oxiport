# oxiport-pygments

A drop-in replacement for [Pygments](https://github.com/pygments/pygments) with its core written in Rust. It has the
same lexers, formatters, styles, filters, options and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/pygments/) shows every benchmark and the main differences.

```sh
pip install oxiport-pygments
```

```diff
-from pygments import highlight
-from pygments.lexers import PythonLexer
-from pygments.formatters import HtmlFormatter
+from oxiport_pygments import highlight
+from oxiport_pygments.lexers import PythonLexer
+from oxiport_pygments.formatters import HtmlFormatter
```

```python
highlight("print('hello')", PythonLexer(), HtmlFormatter())
```

The command-line tool is `oxiport-pygmentize` or `python -m oxiport_pygments`.

Lexers that you wrote yourself get faster too: change their imports, and their rules run in Rust. Tools such as Sphinx,
Rich and IPython import `pygments` by themselves, so they keep using the original.

## Speed

| Operation | Pygments | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Python file to HTML | 32.7 ms | 1.39 ms | 24x |
| JavaScript file to HTML | 21.3 ms | 1.45 ms | 15x |
| C file to HTML | 35.4 ms | 7.16 ms | 4.9x |
| JSON file to HTML | 4.61 ms | 0.415 ms | 11x |
| YAML file to HTML | 10.6 ms | 1.09 ms | 9.8x |
| HTML file to HTML | 7.05 ms | 1.03 ms | 6.8x |
| Shell session to HTML | 13.8 ms | 4.58 ms | 3x |
| Python file to a terminal, 16 colors | 33.9 ms | 1.12 ms | 30x |
| Python file to a terminal, 256 colors | 34.6 ms | 1.15 ms | 30x |
| Python file to LaTeX | 47.4 ms | 16.1 ms | 2.9x |
| List the tokens of a Python file | 30.1 ms | 1.6 ms | 19x |
| Python snippet of 11 lines to HTML | 0.546 ms | 0.0386 ms | 14x |
| One line of Python to HTML | 0.0146 ms | 0.008 ms | 1.8x |
| Tiny HTTP request to HTML | 0.013 ms | 0.0188 ms | 0.69x |
| List the tokens of a Delphi file (Python code) | 9.06 ms | 9.22 ms | 1x |
| Guess the language (Python code) | 0.779 ms | 0.789 ms | 1x |
| Start Python and highlight one line | 114 ms | 132 ms | 0.86x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, Pygments 2.21.0, on Dec 22, 2026. Run `pytest bench` to
measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of two runs. Starting
Python alone takes about 50 ms.

Lexers gain less when they contain Python functions of their own, such as C and shell sessions. A few have no rules at
all, such as Delphi, and run at the original's speed. A text of a few words in one of those languages can take some
microseconds longer than before, and the first highlight after starting Python takes about 20 ms longer. Formatters
other than HTML and terminal are the original Python code, and so is guessing the language.

## Compatibility

All 5,329 passing upstream tests of Pygments 2.21.0 also pass here, unmodified. Damaged sample files, random lexers and
random patterns are also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/pygments/COMPAT.md) lists the known differences.

Wheels support CPython 3.9 and newer.

## Credits and license

The API, the lexers, the styles and the Python code come from [Pygments](https://github.com/pygments/pygments) by Georg
Brandl, Matthäus Chajdas and contributors. `AUTHORS` names all of them.

Released under the BSD-2-Clause license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
