# oxiport-ftfy

A drop-in replacement for [ftfy](https://github.com/rspeer/python-ftfy) by Robyn Speer, with its core rewritten in Rust.
It has the same functions, arguments, explanations and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/ftfy/) shows every benchmark and the main differences.

```sh
pip install oxiport-ftfy
```

```diff
-import ftfy
+import oxiport_ftfy as ftfy
```

```python
ftfy.fix_text("âœ” No problems, l’humanitÃ©")
# "✔ No problems, l'humanité"

ftfy.fix_and_explain("sÃ³")
# ExplainedText(text='só', explanation=[('encode', 'latin-1'), ('decode', 'utf-8')])
```

The command is called `oxiport-ftfy` and takes the same arguments as `ftfy`.

## Speed

| Operation | ftfy | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Fix two English words | 0.0098 ms | 0.00127 ms | 7x |
| Fix one garbled word | 0.0206 ms | 0.00182 ms | 11x |
| Fix 100 lines of English | 1.36 ms | 0.0064 ms | 212x |
| Fix 100 lines of French | 3.06 ms | 0.0564 ms | 54x |
| Fix 100 lines of Japanese | 1.52 ms | 0.0397 ms | 38x |
| Fix 100 garbled lines | 9.13 ms | 0.349 ms | 26x |
| Fix 100 lines with HTML entities | 3.31 ms | 0.284 ms | 11x |
| Fix 100 lines of fullwidth letters | 1.81 ms | 0.0333 ms | 54x |
| Fix and explain a short text | 0.0268 ms | 0.0033 ms | 8x |
| Check 100 lines of French with is_bad | 0.996 ms | 0.0245 ms | 40x |
| Fix 100 lines that all have half of a surrogate pair | 2.81 ms | 3.69 ms | 0.7x |
| Start Python and import the library | 254 ms | 257 ms | 1x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, ftfy 6.3.1, on Dec 23, 2026. Run `pytest bench` to
measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of two runs. Starting
Python alone takes about 47 ms.

Text that nothing has to be done to gains the most, because Rust sees that quickly. Some input goes through the original
Python code at about its speed or a little slower, such as text with half of a surrogate pair. COMPAT.md lists those
cases.

## Compatibility

All upstream tests of ftfy 6.3.1 give the same results here, unmodified: 336 pass, and the 10 that upstream marks as
known failures fail here too. Random garbled text with random options is also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/ftfy/COMPAT.md) lists the known differences.

Wheels support CPython 3.9 and newer.

## Credits and license

ftfy is the work of [Robyn Speer](https://github.com/rspeer). The API, the Python code and the rules that recognise
garbled text all come from [ftfy](https://github.com/rspeer/python-ftfy); the Rust core is a translation of them. If you
use this package for research, please cite ftfy itself, as [its README](https://github.com/rspeer/python-ftfy#citing-ftfy)
asks.

Released under the Apache-2.0 license, the same as the original. The notices of the Rust crates inside the compiled files
are in `THIRD-PARTY-LICENSES.txt`.
