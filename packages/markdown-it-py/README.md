# oxiport-markdown-it-py

A drop-in replacement for [markdown-it-py](https://github.com/executablebooks/markdown-it-py) with its parser and HTML
renderer written in Rust. It has the same classes, presets, rules, options, tokens and HTML.

The [website](https://oxiport.whoispasindu.workers.dev/tools/markdown-it-py/) shows every benchmark and the main
differences.

```sh
pip install oxiport-markdown-it-py
```

```diff
-from markdown_it import MarkdownIt
+from oxiport_markdown_it import MarkdownIt
```

```python
md = MarkdownIt("commonmark", {"typographer": True}).enable("table")
md.render("# Hello\n\nThis is *fast*.")
# '<h1>Hello</h1>\n<p>This is <em>fast</em>.</p>\n'
md.parse("*tokens*")  # the same Token objects
```

## Speed

| Operation | markdown-it-py | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| A page, 3 KB | 2.68 ms | 0.157 ms | 17x |
| The page with `typographer` | 3.05 ms | 0.189 ms | 16x |
| A long document, 83 KB | 71.5 ms | 5.87 ms | 12x |
| Plain words, 12 KB | 0.363 ms | 0.0622 ms | 5.8x |
| `parse` the page into tokens | 2.38 ms | 0.414 ms | 5.7x |
| The page with a `highlight` function | 2.6 ms | 0.651 ms | 4x |
| The page with your own render rule | 2.47 ms | 0.62 ms | 4x |
| A comment, 102 characters | 0.105 ms | 0.03 ms | 3.5x |
| `renderInline` of the comment | 0.0786 ms | 0.0287 ms | 2.7x |
| `parse` the comment into tokens | 0.0748 ms | 0.0321 ms | 2.3x |
| `MarkdownIt()` and one comment | 0.414 ms | 0.345 ms | 1.2x |
| The page with the `gfm-like` preset | 3.85 ms | 4.4 ms | 0.88x |
| Start Python, import and convert once | 196 ms | 202 ms | 0.97x |

Very short texts of a few words gain nothing: before it starts, the port checks that the library is still as it was,
which costs about as much as converting such a text in Python. With `linkify` on, as in the `gfm-like` preset,
everything runs in Python.

## What runs in Rust

`render`, `renderInline`, `parse` and `parseInline`, with the library's own rules, any of them switched on or off, and
all options. With a `highlight` function or render rules of your own, Rust parses and Python writes the HTML.

Parser rules of your own, so also the plugins of `mdit-py-plugins` that add them, a changed `validateLink` or
`normalizeLink`, subclasses of `MarkdownIt`, and `linkify` run in the original Python code, which is part of this
package.

Plugins and programs from other packages import `markdown_it`. To use them, let that name stand for the port before you
import them:

```python
import importlib, pkgutil, sys
import oxiport_markdown_it

sys.modules["markdown_it"] = oxiport_markdown_it
for found in pkgutil.walk_packages(oxiport_markdown_it.__path__, "oxiport_markdown_it."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
```

## Compatibility

The upstream tests of markdown-it-py 4.4.0 also pass here, unmodified. Random documents, options and rules are also
compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/markdown-it-py/COMPAT.md) lists the known
differences.

The `commonmark` preset, and `html=True`, keep raw HTML. Use them only for text that you trust, or clean the result with
a sanitizer.

Wheels support CPython 3.10 and newer, like the original.

## Credits and license

The API, the rules and the Python code come from [markdown-it-py](https://github.com/executablebooks/markdown-it-py) by
Chris Sewell and the Executable Books project, itself a port of
[markdown-it](https://github.com/markdown-it/markdown-it) by Vitaly Puzrin and Alex Kocharin.

Released under the MIT license, the same as the original; see `LICENSE` and `LICENSE.markdown-it`. The notices of the
Rust crates inside the compiled files are in `THIRD-PARTY-LICENSES.txt`.
