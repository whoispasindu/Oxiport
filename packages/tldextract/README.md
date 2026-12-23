# oxiport-tldextract

A drop-in replacement for [tldextract](https://github.com/john-kurkowski/tldextract) with its core written in Rust. It has
the same functions, arguments, results and command.

The [website](https://oxiport.whoispasindu.workers.dev/tools/tldextract/) shows every benchmark and the main differences.

```sh
pip install oxiport-tldextract
```

```diff
-import tldextract
+import oxiport_tldextract as tldextract
```

```python
tldextract.extract("http://forums.bbc.co.uk/")
# ExtractResult(subdomain='forums', domain='bbc', suffix='co.uk', is_private=False)

tldextract.extract("http://forums.bbc.co.uk/").top_domain_under_public_suffix
# 'bbc.co.uk'
```

The command is `oxiport-tldextract`. Like the original, the library downloads the newest list of public suffixes when it is
first used, and keeps it in a cache folder.

## Speed

| Operation | tldextract | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| 1,000 URLs with Chinese names in ASCII code (`xn--`) | 34.7 ms | 0.814 ms | 42x |
| 1,000 URLs with IPv6 addresses | 3.2 ms | 0.604 ms | 5.2x |
| 1,000 URLs with IPv4 addresses | 2.06 ms | 0.656 ms | 3.1x |
| 1,000 long URLs with a user, port and path | 2.49 ms | 0.759 ms | 3.2x |
| 1,000 ordinary URLs | 2.27 ms | 0.704 ms | 3.2x |
| 1,000 URLs with a wildcard suffix | 2.17 ms | 1.01 ms | 2.1x |
| 1,000 URLs with private suffixes | 2.19 ms | 0.722 ms | 3x |
| 1,000 bare names such as `site.org` | 1.74 ms | 0.663 ms | 2.6x |
| 1,000 names without a known suffix | 1.77 ms | 0.694 ms | 2.5x |
| 1,000 URLs with Chinese names | 2.62 ms | 1.37 ms | 1.9x |
| First call, which reads the list of suffixes | 20.7 ms | 9.05 ms | 2.2x |
| Start Python and import the library | 431 ms | 164 ms | 2.6x |
| Start Python, import the library and split one URL | 450 ms | 158 ms | 2.8x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, tldextract 5.4.0, on Dec 23, 2026. Run `pytest bench` to
measure it yourself. Both libraries ran on the same processor cores with the list of suffixes that they ship, and the table
shows the lower of two runs. Starting Python alone takes about 46 ms.

## Compatibility

All 92 upstream tests of tldextract 5.4.0 that test the library also pass here, unmodified. Random URLs and random lists of
suffixes are also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/tldextract/COMPAT.md) lists the known differences.

Wheels support CPython 3.10 and newer, like the original.

## Credits and license

The API and the Python code come from [tldextract](https://github.com/john-kurkowski/tldextract) by John Kurkowski and
contributors.

Released under the BSD 3-Clause license, the same as the original. The package also contains a copy of the
[Public Suffix List](https://publicsuffix.org/), which is under the Mozilla Public License 2.0. The notices of the Rust
crates inside the compiled files are in `THIRD-PARTY-LICENSES.txt`.
