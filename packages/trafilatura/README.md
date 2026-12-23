# oxiport-trafilatura

A drop-in replacement for [trafilatura](https://github.com/adbar/trafilatura) with its core written in Rust. It has the same
functions, arguments, results and command.

The [website](https://oxiport.whoispasindu.workers.dev/tools/trafilatura/) shows every benchmark and the main differences.

```sh
pip install oxiport-trafilatura
```

```diff
-import trafilatura
+import oxiport_trafilatura as trafilatura
```

```python
page = trafilatura.fetch_url("https://example.org/")

trafilatura.extract(page)
# the main text of the page

trafilatura.extract(page, output_format="markdown", include_links=True)
# the same text as Markdown, with its links
```

The command is `oxiport-trafilatura`.

## Speed

| Operation | trafilatura | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Extract the text of 6 pages | 47.1 ms | 10.4 ms | 4.5x |
| Fast mode | 36.1 ms | 6.93 ms | 5.2x |
| Favor precision | 56.1 ms | 10.2 ms | 5.5x |
| Favor recall | 36.6 ms | 7.21 ms | 5x |
| With links and images | 45.8 ms | 10.4 ms | 4.4x |
| Leave out repeated text | 46.5 ms | 14 ms | 3.3x |
| As Markdown | 51.6 ms | 10.2 ms | 5x |
| As JSON | 50.3 ms | 13.4 ms | 3.7x |
| As XML | 49.3 ms | 17.3 ms | 2.8x |
| As TEI, which has metadata | 85 ms | 53.5 ms | 1.5x |
| With metadata | 83.5 ms | 48.5 ms | 1.7x |
| `bare_extraction` | 46.6 ms | 10.3 ms | 4.5x |
| One page with 5,000 sentences | 257 ms | 46.1 ms | 5.5x |
| `html2txt` | 5.14 ms | 5.17 ms | 1x |
| Start Python and import the library | 572 ms | 581 ms | 1x |
| Start Python and extract one page | 570 ms | 572 ms | 1x |

## Compatibility

All 5,255 upstream tests of trafilatura 2.4.0 that test the library also pass here, unmodified. Random pages with random
options are also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/trafilatura/COMPAT.md) lists the known differences.

Wheels support CPython 3.10 and newer, like the original.

## Credits and license

The API and the Python code come from [trafilatura](https://github.com/adbar/trafilatura) by Adrien Barbaresi and
contributors. If you use it in research, please cite the original, as its
[documentation](https://trafilatura.readthedocs.io/) asks.

Released under the Apache License 2.0, the same as the original. trafilatura contains adapted code from
[readability-lxml](https://github.com/buriy/python-readability), also under the Apache License 2.0, and from
[jusText](https://github.com/miso-belica/jusText), under the BSD 2-Clause license. The notices of the Rust crates inside the
compiled files are in `THIRD-PARTY-LICENSES.txt`.
