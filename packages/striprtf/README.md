# oxiport-striprtf

A drop-in replacement for [striprtf](https://github.com/joshy/striprtf) 0.0.35 that converts RTF to plain text in Rust.

```sh
pip install oxiport-striprtf
```

```diff
-from striprtf.striprtf import rtf_to_text
+from oxiport_striprtf.striprtf import rtf_to_text
```

```python
rtf_to_text(r"{\rtf1\ansi Hello {\b World}!\par}")
# 'Hello World!\n'
```

The [package page](https://oxiport.whoispasindu.workers.dev/tools/striprtf/) has the release details.

## Speed

| Operation | striprtf | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Picture, 100 KB of hex digits | 24.2 ms | 0.112 ms | 217x |
| Document, 500 KB | 137 ms | 1.68 ms | 81x |
| Hyperlink in every paragraph | 2.18 ms | 0.032 ms | 68x |
| Letter, 14 KB, with accents | 4.01 ms | 0.0679 ms | 59x |
| Table with 500 rows | 6.65 ms | 0.144 ms | 46x |
| Short note, 300 bytes | 0.0558 ms | 0.0022 ms | 25x |
| Picture, raw bytes | 0.0514 ms | 0.0137 ms | 3.8x |
| Picture, raw bytes with characters outside ASCII | 0.0515 ms | 0.0678 ms | 0.76x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. Pictures stored as raw bytes
outside ASCII are slower than in the original.

## Compatibility

The port keeps the original Python module and falls back to it for inputs outside the Rust path and for conversion
errors. Wheels support CPython 3.9 and newer. [COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/striprtf/COMPAT.md) covers the cases that use Python.

The API, Python code and tests come from [striprtf](https://github.com/joshy/striprtf) by Joshy Cyriac and its
contributors. Both projects use the BSD-3-Clause license. The notices for Rust dependencies are in
`THIRD-PARTY-LICENSES.txt`.
