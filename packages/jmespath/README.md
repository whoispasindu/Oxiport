# oxiport-jmespath

A drop-in replacement for [jmespath](https://github.com/jmespath/jmespath.py) with its loops and its parser written in
Rust. It has the same functions, classes, options, results and errors.

The [website](https://oxiport.whoispasindu.workers.dev/tools/jmespath/) shows every benchmark and the main differences.

```sh
pip install oxiport-jmespath
```

```diff
-import jmespath
+import oxiport_jmespath as jmespath
```

```python
data = {"servers": [{"name": "a", "state": "up"}, {"name": "b", "state": "down"}]}
jmespath.search("servers[?state == 'up'].name", data)
# ['a']
```

## Speed

| Operation | jmespath | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Filter 1,000 objects and build a new one from each | 6.35 ms | 0.435 ms | 15x |
| `max_by` with 1,000 objects | 0.526 ms | 0.0557 ms | 9.4x |
| `sort_by` with 1,000 objects | 0.54 ms | 0.102 ms | 5.3x |
| One field of 1,000 objects | 0.318 ms | 0.0704 ms | 4.5x |
| Compile an expression of 90 characters | 0.0313 ms | 0.00866 ms | 3.6x |
| `sum` of 100,000 numbers | 6.12 ms | 2.33 ms | 2.6x |
| One field of one object | 0.00169 ms | 0.0016 ms | 1.1x |
| One field of 20 objects | 0.00657 ms | 0.00645 ms | 1x |
| `a.b.c` | 0.00173 ms | 0.00174 ms | 1x |
| Compile `a.b.c` | 0.00504 ms | 0.00501 ms | 1x |
| Start Python, import and search once | 133 ms | 170 ms | 0.78x |

Run `pytest bench` to measure it yourself.

Rust takes over where the work grows with the data: projections and filters over 24 or more elements, functions such as
`sort_by` on long arrays, and parsing long expressions. Short searches, such as picking one field, run the same Python
code as the original and take about as long.

## Differences

`COMPAT.md` lists the few differences. Everything that the Rust code does not handle runs the original's Python code,
which is inside this package.

## Credits

This package contains the Python code of [jmespath](https://github.com/jmespath/jmespath.py) 1.1.0 by James Saryerwinnie
and contributors, under the MIT license. See `LICENSE`.
