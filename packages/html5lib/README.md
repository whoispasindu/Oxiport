# oxiport-html5lib

A drop-in replacement for [html5lib](https://github.com/html5lib/html5lib-python) 1.1 that tokenizes HTML and builds
default ElementTree trees in Rust.

```sh
pip install oxiport-html5lib
```

```diff
-import html5lib
+import oxiport_html5lib as html5lib
```

```python
import oxiport_html5lib

tree = oxiport_html5lib.parse("<p>Hello <b>world</b>")
print(tree.tag)
# {http://www.w3.org/1999/xhtml}html
```

The [package page](https://oxiport.whoispasindu.workers.dev/tools/html5lib/) has the release details.

## Speed

| Operation | html5lib | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Article page, 25 KB | 14.9 ms | 1.05 ms | 14x |
| Table with 1,000 rows | 33.9 ms | 2.74 ms | 12x |
| Broken page with unclosed and misnested tags | 8.71 ms | 0.785 ms | 11x |
| Bytes with `<meta charset>` | 0.919 ms | 0.136 ms | 6.7x |
| Small page | 0.134 ms | 0.0409 ms | 3.3x |
| `parseFragment` of a comment | 0.076 ms | 0.0408 ms | 1.9x |
| `serialize` | 6.52 ms | 6.78 ms | 0.96x |
| `treebuilder="lxml"` | 0.257 ms | 0.278 ms | 0.92x |
| `treebuilder="dom"` | 0.165 ms | 0.18 ms | 0.92x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. The `lxml` and `dom` tree
builders and `serialize` stay in Python and run at about the original's speed.

## Compatibility

The port keeps the original Python classes, attributes, error lists, and fallback paths. It runs the default
`xml.etree.ElementTree` parser in Rust and builds the internal tree-builder wrapper nodes only when asked. Wheels
support CPython 3.9 and newer. [COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/html5lib/COMPAT.md) covers the cases that stay in Python.

The API, Python code and tests come from [html5lib](https://github.com/html5lib/html5lib-python) by James Graham and
other contributors. Both projects use the MIT license. The notices for Rust dependencies are in
`THIRD-PARTY-LICENSES.txt`.
