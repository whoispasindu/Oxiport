# oxiport-chardet

A drop-in replacement for [chardet](https://github.com/chardet/chardet), with its detection pipeline rewritten in Rust.
It has the same functions, arguments, confidence values and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/chardet/) shows every benchmark and the main differences.

```sh
pip install oxiport-chardet
```

```diff
-import chardet
+import oxiport_chardet as chardet
```

```python
chardet.detect("Съешь же ещё этих мягких французских булок, да выпей чаю.".encode("koi8-r"))
# {'encoding': 'KOI8-R', 'confidence': 0.21167114437282675, 'language': 'ru', 'mime_type': 'text/plain'}
```

The command is called `oxiport-chardetect` and takes the same arguments as `chardetect`.

## Speed

| Operation | chardet | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Detect two English words | 0.0772 ms | 0.0025 ms | 30x |
| Detect 9 KB of English | 0.348 ms | 0.0082 ms | 42x |
| Detect 1 KB of Russian in UTF-8 | 0.224 ms | 0.0055 ms | 40x |
| Detect 200 KB of Russian in UTF-8 | 0.654 ms | 0.189 ms | 3x |
| Detect 700 bytes of French in Windows-1252 | 0.747 ms | 0.0246 ms | 30x |
| Detect 600 bytes of Russian in Windows-1251 | 0.472 ms | 0.0076 ms | 62x |
| Detect 200 KB of Russian in Windows-1251 | 11.3 ms | 0.0738 ms | 153x |
| Detect 600 bytes of Japanese in Shift JIS | 0.501 ms | 0.0096 ms | 52x |
| List all encodings for 600 bytes of Russian | 0.484 ms | 0.0176 ms | 27x |
| Read the declared encoding of 13 KB of HTML | 0.383 ms | 0.0285 ms | 13x |
| Recognise a PNG file | 0.0322 ms | 0.0176 ms | 1.8x |
| Start Python, import the library and detect once | 291 ms | 137 ms | 2x |
| Start Python and import the library | 152 ms | 139 ms | 1x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, chardet 7.7.0 with its own compiled files, on Dec 23,
2026. Run `pytest bench` to measure it yourself. Both libraries ran on the same processor cores, and the table shows the
lower of two runs. Starting Python alone takes about 42 ms.

Text in older encodings gains the most, because it has to be compared with hundreds of language models. The original also
reads those models when it first needs them, which takes about 0.15 s. Here they are part of the compiled file. Files that
are recognised by their first bytes were already fast.

## Compatibility

12,024 upstream tests of chardet 7.7.0 pass here, unmodified, and the 12 that upstream marks as known failures fail here
too. They check each of its 3,165 sample files. Random text, bytes and options are also compared with the original on
every change. [COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/chardet/COMPAT.md) lists the known
differences.

Wheels support CPython 3.10 and newer.

## Credits and license

chardet 7 is the work of [Dan Blanchard](https://github.com/dan-blanchard). The API, the Python code, the detection method
and the language models all come from [chardet](https://github.com/chardet/chardet); the Rust core is a translation of
them.

Released under the 0BSD license, the same as the original. The notices of the Rust crates inside the compiled files are in
`THIRD-PARTY-LICENSES.txt`.
