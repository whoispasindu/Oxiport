# oxiport-pylatexenc

A drop-in replacement for [pylatexenc](https://github.com/phfaist/pylatexenc) 2.12 that parses LaTeX and encodes Unicode in Rust.

```sh
pip install oxiport-pylatexenc
```

```diff
-from pylatexenc.latexwalker import LatexWalker
+from oxiport_pylatexenc.latexwalker import LatexWalker
```

```python
from oxiport_pylatexenc.latex2text import LatexNodes2Text
from oxiport_pylatexenc.latexencode import unicode_to_latex
from oxiport_pylatexenc.latexwalker import LatexWalker

source = r"Hello, \textbf{Ada}!"
nodes, pos, length = LatexWalker(source).get_latex_nodes()
print([node.latex_verbatim() for node in nodes])
print(LatexNodes2Text().latex_to_text(source))
print(unicode_to_latex("Zoë"))
```

The commands are `oxiport-latexwalker`, `oxiport-latex2text`, and `oxiport-latexencode`.
The [package page](https://oxiport.whoispasindu.workers.dev/tools/pylatexenc/) has the release details.

## Speed

| Operation | pylatexenc | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Parse 4 KB of plain words | 9.67 ms | 0.11 ms | 87x |
| Encode 1 KB of ASCII | 0.338 ms | 0.0071 ms | 48x |
| Encode 1 KB of mixed Unicode | 0.407 ms | 0.0132 ms | 31x |
| Parse a 4 KB article | 8.15 ms | 0.349 ms | 23x |
| 4 KB article to plain text | 9.03 ms | 1.21 ms | 7.5x |
| Parse a short name, `LatexWalker` | 0.0847 ms | 0.0354 ms | 2.4x |
| Short name to plain text, `latex_to_text` | 0.0861 ms | 0.0376 ms | 2.3x |
| Encode a short name, `unicode_to_latex` | 0.0061 ms | 0.0033 ms | 1.8x |
| Parse a group that is never closed | 0.104 ms | 0.122 ms | 0.85x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. LaTeX with errors is parsed
twice, which takes about 18 µs longer for short text.

## Compatibility

The port uses the original classes and supports CPython 3.9 and newer.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/pylatexenc/COMPAT.md) describes when the original Python code runs.

The API, Python code and tests come from [pylatexenc](https://github.com/phfaist/pylatexenc)
by Philippe Faist and its contributors. Both projects use the MIT license.
The notices for Rust dependencies are in `THIRD-PARTY-LICENSES.txt`.
