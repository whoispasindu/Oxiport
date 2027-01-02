# Oxiport

Rust-powered drop-in replacements for slow Python libraries. Change one import, keep the same API.

**[See the website](https://oxiport.whoispasindu.workers.dev)** for benchmarks, progress and the main differences.

| Package | Replaces | Upstream tests | Speed |
| --- | --- | --- | --- |
| [oxiport-dateparser](packages/dateparser) | [dateparser](https://github.com/scrapinghub/dateparser) 1.5.1 | 25,680 of 25,680 pass | up to 38x |
| [oxiport-exifread](packages/exifread) | [ExifRead](https://github.com/ianare/exif-py) 3.5.1 | 31 of 31 pass | up to 385x |
| [oxiport-icalendar](packages/icalendar) | [icalendar](https://github.com/collective/icalendar) 7.3.3 | 17,786 of 17,786 pass | up to 29x |
| [oxiport-idna](packages/idna) | [idna](https://github.com/kjd/idna) 3.22 | 6,476 of 6,476 pass | up to 27x |
| [oxiport-inflect](packages/inflect) | [inflect](https://github.com/jaraco/inflect) 7.6.0 | 273 of 273 pass | up to 32x |
| [oxiport-jmespath](packages/jmespath) | [jmespath](https://github.com/jmespath/jmespath.py) 1.1.0 | 991 of 991 pass | up to 15x |
| [oxiport-json5](packages/json5) | [json5](https://github.com/dpranke/pyjson5) 0.17.3 | 79 of 79 pass | up to 3,486x |
| [oxiport-jsbeautifier](packages/jsbeautifier) | [jsbeautifier](https://github.com/beautifier/js-beautify) 2.0.3 | 12 of 12 pass | up to 19x |
| [oxiport-json-repair](packages/json-repair) | [json-repair](https://github.com/mangiucugna/json_repair) 0.64.11 | 640 of 640 pass | up to 51x |
| [oxiport-jsonpatch](packages/jsonpatch) | [jsonpatch](https://github.com/stefankoegl/python-json-patch) 1.49 | 400 of 400 pass | up to 11x |
| [oxiport-langdetect](packages/langdetect) | [langdetect](https://github.com/Mimino666/langdetect) 1.0.9 | 8 of 8 pass | up to 50x |
| [oxiport-langchain-text-splitters](packages/langchain-text-splitters) | [langchain-text-splitters](https://github.com/langchain-ai/langchain/tree/master/libs/text-splitters) 1.2.0 | 159 of 159 pass | up to 15x |
| [oxiport-linkify-it-py](packages/linkify-it-py) | [linkify-it-py](https://github.com/tsutsu3/linkify-it-py) 2.2.3 | 306 of 306 pass | up to 20x |
| [oxiport-num2words](packages/num2words) | [num2words](https://github.com/savoirfairelinux/num2words) 0.5.14 | 1,434 of 1,434 pass | up to 79x |
| [oxiport-jsonschema](packages/jsonschema) | [jsonschema](https://github.com/python-jsonschema/jsonschema) 4.26.0 | 7,288 of 7,288 pass | up to 23x |
| [oxiport-markdown-it-py](packages/markdown-it-py) | [markdown-it-py](https://github.com/executablebooks/markdown-it-py) 4.4.0 | 1,499 of 1,499 pass | up to 17x |
| [oxiport-mistune](packages/mistune) | [mistune](https://github.com/lepture/mistune) 3.4.0 | 1,324 of 1,324 pass | up to 23x |
| [oxiport-openpyxl](packages/openpyxl) | [openpyxl](https://foss.heptapod.net/openpyxl/openpyxl) 3.1.5 | 2,588 of 2,592 pass | up to 10x |
| [oxiport-parso](packages/parso) | [parso](https://github.com/davidhalter/parso) 0.8.8 | 1,986 of 1,986 pass | up to 6x |
| [oxiport-pdfminer-six](packages/pdfminer-six) | [pdfminer.six](https://github.com/pdfminer/pdfminer.six) 20260107 | 240 of 242 pass | up to 11x |
| [oxiport-phonenumbers](packages/phonenumbers) | [phonenumbers](https://github.com/daviddrysdale/python-phonenumbers) 9.0.46 | 329 of 329 pass | up to 22x |
| [oxiport-pathspec](packages/pathspec) | [pathspec](https://github.com/cpburnz/python-pathspec) 1.1.1 | 473 of 473 pass | up to 10x |
| [oxiport-prettytable](packages/prettytable) | [prettytable](https://github.com/prettytable/prettytable) 3.19.0 | 342 of 342 pass | up to 30x |
| [oxiport-pycparser](packages/pycparser) | [pycparser](https://github.com/eliben/pycparser) 3.12 | 451 of 451 pass | up to 21x |
| [oxiport-pygments](packages/pygments) | [Pygments](https://github.com/pygments/pygments) 2.21.1 | 5,431 of 5,431 pass | up to 30x |
| [oxiport-pyphen](packages/pyphen) | [Pyphen](https://github.com/Kozea/Pyphen) 0.19.0 | 17 of 17 pass | up to 24x |
| [oxiport-pyspellchecker](packages/pyspellchecker) | [pyspellchecker](https://github.com/barrust/pyspellchecker) 0.9.1 | 59 of 59 pass | up to 104x |
| [oxiport-sacrebleu](packages/sacrebleu) | [sacrebleu](https://github.com/mjpost/sacrebleu) 2.6.0 | 139 of 139 pass | up to 64x |
| [oxiport-sqlparse](packages/sqlparse) | [sqlparse](https://github.com/andialbrecht/sqlparse) 0.6.1 | 538 of 538 pass | up to 184x |
| [oxiport-tabulate](packages/tabulate) | [tabulate](https://github.com/astanin/python-tabulate) 0.10.0 | 318 of 318 pass | up to 37x |
| [oxiport-tinycss2](packages/tinycss2) | [tinycss2](https://github.com/Kozea/tinycss2) 1.5.1 | 16,968 of 16,968 pass | up to 7x |
| [oxiport-tomlkit](packages/tomlkit) | [tomlkit](https://github.com/python-poetry/tomlkit) 0.15.3 | 1,482 of 1,482 pass | up to 38x |
| [oxiport-faker](packages/faker) | [Faker](https://github.com/joke2k/faker) 40.83.0 | 2,685 of 2,685 pass | up to 8.3x |
| [oxiport-tldextract](packages/tldextract) | [tldextract](https://github.com/john-kurkowski/tldextract) 5.4.0 | 92 of 92 pass | up to 42x |
| [oxiport-trafilatura](packages/trafilatura) | [trafilatura](https://github.com/adbar/trafilatura) 2.4.0 | 5,255 of 5,255 pass | up to 5.5x |
| [oxiport-unidiff](packages/unidiff) | [unidiff](https://github.com/matiasb/python-unidiff) 1.0.1 | 69 of 69 pass | up to 13x |
| [oxiport-xlrd](packages/xlrd) | [xlrd](https://github.com/python-excel/xlrd) 2.0.2 | 84 of 84 pass | up to 12x |
| [oxiport-xlsxwriter](packages/xlsxwriter) | [XlsxWriter](https://github.com/jmcnamara/XlsxWriter) 3.3.7 | 1,915 of 1,915 pass | up to 5.6x |
| [oxiport-xmltodict](packages/xmltodict) | [xmltodict](https://github.com/martinblech/xmltodict) 1.1.1 | 329 of 329 pass | up to 27x |
| [oxiport-ftfy](packages/ftfy) | [ftfy](https://github.com/rspeer/python-ftfy) 6.3.1 | 336 of 336 pass | up to 212x |
| [oxiport-chardet](packages/chardet) | [chardet](https://github.com/chardet/chardet) 7.8.0 | 12,864 of 12,864 pass | up to 42x |
| [oxiport-humanize](packages/humanize) | [humanize](https://github.com/python-humanize/humanize) 4.17.0 | 891 of 891 pass | up to 17x |
| [oxiport-markdown](packages/markdown) | [Markdown](https://github.com/Python-Markdown/markdown) 3.11.5 | 1,355 of 1,355 pass | up to 19x |
| [oxiport-snowballstemmer](packages/snowballstemmer) | [snowballstemmer](https://github.com/snowballstem/snowball) 3.2.1 | 38 of 38 word lists pass | up to 98x |
| [oxiport-qrcode](packages/qrcode) | [qrcode](https://github.com/lincolnloop/python-qrcode) 8.3.1 | 213 of 213 pass | up to 140x |

Each package has its own license, kept from the library it replaces. Everything outside `packages/` is under the
[MIT license](LICENSE).

Want another library in Rust? [Request it](https://github.com/whoispasindu/Oxiport/issues/new?template=request-tool.yml).

## Development

You need [Rust](https://rustup.rs) and [uv](https://docs.astral.sh/uv/).

```sh
uv venv
uv pip install maturin ruff --group packages/pyspellchecker/pyproject.toml:dev
maturin develop --release -m packages/pyspellchecker/Cargo.toml
pytest packages/pyspellchecker/tests
```

The website is in [site](site), and [RELEASING.md](RELEASING.md) explains how to publish.
