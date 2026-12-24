# oxiport-markdown

A drop-in replacement for [Markdown](https://github.com/Python-Markdown/markdown) (Python-Markdown) with its parser
written in Rust. It has the same functions, classes, extensions, options and HTML.

The [website](https://oxiport.whoispasindu.workers.dev/tools/markdown/) shows every benchmark and the main differences.

```sh
pip install oxiport-markdown
```

```diff
-import markdown
+import oxiport_markdown as markdown
```

```python
markdown.markdown("# Hello\n\nThis is *fast*.")
# '<h1>Hello</h1>\n<p>This is <em>fast</em>.</p>'

markdown.markdown("Term\n:   Meaning[^1]\n\n[^1]: A note.", extensions=["extra", "toc"])
```

## Speed

| Operation | Markdown | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| A book of 100 KB | 112 ms | 5.42 ms | 21x |
| A page of 2.9 KB | 3.74 ms | 0.215 ms | 17x |
| `convert` with `extra` and `toc` | 7.15 ms | 0.469 ms | 15x |
| Plain paragraphs, 12 KB | 1.91 ms | 0.133 ms | 14x |
| `markdown` with `extra` and `toc` | 7.62 ms | 0.543 ms | 14x |
| A comment of 102 characters | 0.202 ms | 0.0342 ms | 5.9x |
| The same with code coloured by Pygments | 13.1 ms | 6.19 ms | 2.1x |
| `markdown` with `extra` and `smarty` | 13.4 ms | 8.3 ms | 1.6x |
| A new `Markdown` object for a comment | 0.335 ms | 0.378 ms | 0.89x |
| Start Python and convert once | 169 ms | 189 ms | 0.9x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, Markdown 3.11.4, on Dec 24, 2026. Run `pytest bench`
to measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of two runs.
`extra` stands for the extension that turns on tables, footnotes, fenced code and more. The text for the extensions has
3.9 KB. Starting Python is part of the last row.

Pygments colours code in Python with both libraries, and `smarty` runs in the original Python code, so documents with
those gain less. Starting is a little slower, because there are more files to load.

## Extensions

All extensions of the original are included. These run in Rust: `abbr`, `admonition`, `attr_list`, `codehilite`,
`def_list`, `extra`, `fenced_code`, `footnotes`, `legacy_em`, `md_in_html`, `nl2br`, `sane_lists`, `tables` and `toc`.
`legacy_attrs`, `meta`, `smarty` and `wikilinks` run in Python, and Rust does the other steps around them.

Your own extensions work too when they import from `oxiport_markdown`. Extensions from other packages import `markdown`.
To use them, let that name stand for the port before you import them:

```python
import importlib, pkgutil, sys
import oxiport_markdown

sys.modules["markdown"] = oxiport_markdown
for found in pkgutil.walk_packages(oxiport_markdown.__path__, "oxiport_markdown."):
    if not found.name.endswith("__main__"):
        sys.modules[found.name[8:]] = importlib.import_module(found.name)
```

Rust does the steps before the first one that an extension adds or changes, and the original Python code does the rest.

## Compatibility

All 1,313 upstream tests of Markdown 3.11.4 also pass here, unmodified. Random documents, options and
changed classes are also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/markdown/COMPAT.md) lists the known differences.

Like the original, this library does not make unsafe HTML safe. Clean the result with a sanitizer if the text comes from
people you do not trust.

Wheels support CPython 3.11 and newer, like the original.

## Credits and license

The API, the rules and the Python code come from [Python-Markdown](https://github.com/Python-Markdown/markdown) by
Manfred Stienstra, Yuri Takhteyev, Waylan Limberg, Dmitry Shachnev, Isaac Muse and contributors.

Released under the BSD 3-Clause license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
