# oxiport-linkify-it-py

A drop-in replacement for [linkify-it-py](https://github.com/tsutsu3/linkify-it-py), which finds links in text, with its
matching in Rust. It has the same classes, methods and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/linkify-it-py/) shows every benchmark and the main
differences.

```sh
pip install oxiport-linkify-it-py
```

```diff
-from linkify_it import LinkifyIt
+from oxiport_linkify_it import LinkifyIt
```

```python
linkify = LinkifyIt()
linkify.test("Site github.com!")
# True
match = linkify.match("Site github.com!")[0]
match.index, match.last_index, match.url
# (5, 15, 'http://github.com')
```

## Speed

| Operation | linkify-it-py | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `match`, 5 KB without a link | 3.15 ms | 0.155 ms | 20x |
| `match`, 7 KB with 120 links | 4.03 ms | 0.33 ms | 12x |
| `match`, 5 KB with 300 links | 2.89 ms | 0.377 ms | 7.6x |
| `pretest`, a sentence without a link | 0.00697 ms | 0.000973 ms | 7.2x |
| `LinkifyIt()` | 0.117 ms | 0.0193 ms | 6.1x |
| `match`, one link | 0.0209 ms | 0.00403 ms | 5.2x |
| `match`, a line with 4 links | 0.036 ms | 0.00726 ms | 5x |
| `test`, a sentence without a link | 0.0068 ms | 0.00165 ms | 4.1x |
| `test`, one link | 0.00678 ms | 0.00234 ms | 2.9x |
| `pretest`, one word | 0.00155 ms | 0.000646 ms | 2.4x |
| `match_at_start`, one link | 0.00648 ms | 0.003 ms | 2.2x |
| `match_at_start`, no link | 0.000662 ms | 0.000557 ms | 1.2x |
| Start Python and find one link | 79.1 ms | 70.8 ms | 1.1x |

## What runs in Rust

`match`, `test`, `pretest` and `match_at_start` with the built-in schemas, aliases of them (`add("skype:", "http:")`),
disabled schemas, all options and your own list of simple TLDs. `Match` objects are the same Python class with the same
attributes.

The original Python code runs for schemas with your own `validate` function or pattern, for changed classes, methods,
patterns or module constants, and in subclasses. Your own `normalize` functions are called as usual. `add`, `set`,
`tlds`, `normalize` and `test_schema_at` are the original Python code; making a `LinkifyIt` is faster because the
patterns are built once.

markdown-it-py imports `linkify_it`. To let it use the port, give the port that name before you import it:

```python
import sys
import oxiport_linkify_it

sys.modules["linkify_it"] = oxiport_linkify_it
```

## Compatibility

The upstream tests of linkify-it-py 2.2.3 also pass here, unmodified, apart from those that need Node.js. Random texts
are also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/linkify-it-py/COMPAT.md) lists the known
differences.

Wheels support CPython 3.10 and newer, like the original.

## Credits and license

The API, the patterns and the Python code come from [linkify-it-py](https://github.com/tsutsu3/linkify-it-py) by
tsutsu3, a Python port of [linkify-it](https://github.com/markdown-it/linkify-it) by Vitaly Puzrin.

Released under the MIT license, the same as the original. The notices of the Rust crates inside the compiled files
are in `THIRD-PARTY-LICENSES.txt`.
