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
| Python file to HTML | 32 ms | 1.35 ms | 24x |
| JavaScript file to HTML | 21.1 ms | 1.41 ms | 15x |
| C file to HTML | 34.5 ms | 7.21 ms | 4.8x |
| JSON file to HTML | 4.65 ms | 0.432 ms | 11x |
| YAML file to HTML | 10.2 ms | 1.08 ms | 9.5x |
| HTML file to HTML | 6.82 ms | 0.97 ms | 7x |
| Shell session to HTML | 14.2 ms | 5.12 ms | 2.8x |
| Python file to a terminal, 16 colors | 33.2 ms | 1.12 ms | 30x |
| Python file to a terminal, 256 colors | 34.6 ms | 1.18 ms | 29x |
| Python file to LaTeX | 46.5 ms | 16 ms | 2.9x |
| List the tokens of a Python file | 31.2 ms | 1.74 ms | 18x |
| Python snippet of 11 lines to HTML | 0.547 ms | 0.0403 ms | 14x |
| One line of Python to HTML | 0.0142 ms | 0.0089 ms | 1.6x |
| Tiny HTTP request to HTML | 0.0127 ms | 0.021 ms | 0.6x |
| List the tokens of a Delphi file (Python code) | 3.98 ms | 3.99 ms | 1x |
| Guess the language (Python code) | 0.794 ms | 0.809 ms | 1x |
| Start Python and highlight one line | 122 ms | 135 ms | 0.91x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, Pygments 2.21.0, on Dec 22, 2026. Run `pytest bench` to
measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of two runs. Starting
Python alone takes about 50 ms.

Lexers gain less when they contain Python functions of their own, such as C and shell sessions. A few have no rules at
all, such as Delphi, and run at the original's speed. A text of a few words in one of those languages can take some
microseconds longer than before, and the first highlight after starting Python takes about 15 ms longer. Formatters
other than HTML and terminal are the original Python code, and so is guessing the language.

## Compatibility

All 5,431 passing upstream tests of Pygments 2.21.1 also pass here, unmodified. Damaged sample files, random lexers and
random patterns are also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/pygments/COMPAT.md) lists the known differences.

Wheels support CPython 3.9 and newer.

## Credits and license

The API, the lexers, the styles and the Python code come from [Pygments](https://github.com/pygments/pygments) by Georg
Brandl, Matthäus Chajdas and contributors. `AUTHORS` names all of them.

Released under the BSD-2-Clause license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
