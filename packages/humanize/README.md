# oxiport-humanize

A drop-in replacement for [humanize](https://github.com/python-humanize/humanize) with its core written in Rust. It has
the same functions, arguments, translations and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/humanize/) shows every benchmark and the main differences.

```sh
pip install oxiport-humanize
```

```diff
-import humanize
+import oxiport_humanize as humanize
```

```python
humanize.naturalsize(3_400_000)
# '3.4 MB'

humanize.precisedelta(273905)
# '3 days, 4 hours, 5 minutes and 5 seconds'

humanize.activate("fr_FR")
humanize.naturaldelta(7200)
# '2 heures'
```

## Speed

| Operation | humanize | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `precisedelta` on 1,000 time spans | 13.4 ms | 0.757 ms | 17x |
| `fractional` on 1,000 numbers | 2.33 ms | 0.224 ms | 10x |
| `metric` on 1,000 numbers | 1.06 ms | 0.181 ms | 5.8x |
| `naturalsize` on 1,000 file sizes | 1.17 ms | 0.313 ms | 3.7x |
| `naturaltime` on 1,000 dates | 1.89 ms | 0.569 ms | 3.3x |
| `scientific` on 1,000 numbers | 0.782 ms | 0.297 ms | 2.6x |
| `intword` on 1,000 numbers | 1.02 ms | 0.415 ms | 2.4x |
| `naturaldelta` on 1,000 time spans | 0.789 ms | 0.322 ms | 2.4x |
| `intcomma` on 1,000 numbers | 0.449 ms | 0.277 ms | 1.6x |
| `apnumber` on 1,000 numbers | 0.258 ms | 0.17 ms | 1.5x |
| `ordinal` on 1,000 numbers | 0.429 ms | 0.28 ms | 1.5x |
| `naturaldate` on 1,000 days | 3.06 ms | 2.14 ms | 1.4x |
| `clamp` on 1,000 numbers | 0.449 ms | 0.454 ms | 1x |
| `precisedelta` in French | 12 ms | 1.76 ms | 6.8x |
| `intcomma` in French | 1.01 ms | 0.314 ms | 3.2x |
| `naturalsize` in French | 1.25 ms | 0.367 ms | 3.4x |
| `naturaltime` in French | 2.29 ms | 0.903 ms | 2.5x |
| Start Python and import the library | 67.5 ms | 74.5 ms | 0.9x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, humanize 4.17.0, on Dec 23, 2026. Run `pytest bench` to
measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of two runs. Starting
Python alone takes about 37 ms.

A single call takes about a microsecond with either library. The port helps programs that write many values, such as large
tables, logs and reports. `naturalday`, `clamp` and `natural_list` run at about the original's speed.

## Compatibility

All 891 upstream tests of humanize 4.17.0 that test the library also pass here, unmodified. Random numbers, dates and
options in all 37 languages are also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/humanize/COMPAT.md) lists the known differences.

Wheels support CPython 3.11 and newer, like the original.

## Credits and license

The API, the Python code and the translations come from [humanize](https://github.com/python-humanize/humanize) by Jason
Moiron, Hugo van Kemenade and contributors.

Released under the MIT license, the same as the original. The notices of the Rust crates inside the compiled files are in
`THIRD-PARTY-LICENSES.txt`.
