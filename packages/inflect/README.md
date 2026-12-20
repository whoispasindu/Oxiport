# oxiport-inflect

A drop-in replacement for [inflect](https://github.com/jaraco/inflect) with its core written in Rust. It has the same
`engine` class, methods, arguments and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/inflect/) shows every benchmark and the main differences.

```sh
pip install oxiport-inflect
```

```diff
-import inflect
+import oxiport_inflect as inflect
```

```python
p = inflect.engine()
p.plural("child")  # 'children'
p.singular_noun("children")  # 'child'
p.a("hour")  # 'an hour'
p.number_to_words(1234)  # 'one thousand, two hundred and thirty-four'
```

## Speed

| Operation | inflect | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Plural of 100 nouns | 5.45 ms | 0.172 ms | 32x |
| Singular of 100 plural nouns | 4.19 ms | 0.209 ms | 20x |
| “A” or “an” for 100 nouns | 1.54 ms | 0.0655 ms | 23x |
| Compare 20 pairs of words | 2.45 ms | 0.0797 ms | 31x |
| Write 1,234,567 in words | 0.0422 ms | 0.0019 ms | 22x |
| Ordinal of 42 | 0.0048 ms | 0.0005 ms | 9.6x |
| Present participle of 20 verbs | 0.506 ms | 0.0235 ms | 22x |
| Join 3 words into a list | 0.0247 ms | 0.0009 ms | 27x |
| Fill in a sentence with inflect() | 0.155 ms | 0.0267 ms | 5.8x |
| Start Python and make one plural | 1610 ms | 122 ms | 13x |
| Plural of 20 nouns with accents | 1.06 ms | 1.15 ms | 0.92x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, inflect 7.6.0, on Dec 21, 2026. Run `pytest bench`
to measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of two runs.
Starting Python alone takes about 50 ms. Most of the original's start time is spent importing it.

Words that are not plain ASCII, such as nouns with accents, run the original Python code, so they are not faster.

## Compatibility

All 273 upstream tests of inflect 7.6.0 pass unmodified, and the 16 that upstream marks as expected failures fail
the same way. Words from the upstream list and random numbers are also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/inflect/COMPAT.md) lists the known differences.

Wheels support CPython 3.9 and newer.

## Credits and license

The API and the fallback code come from [inflect](https://github.com/jaraco/inflect) by Paul Dyson, maintained by Jason
R. Coombs and contributors.

Released under the MIT license, the same as the original. The notices of the Rust crates inside the compiled files are
in `THIRD-PARTY-LICENSES.txt`.
