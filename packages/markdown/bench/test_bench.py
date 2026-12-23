"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_markdown

original = pytest.importorskip("markdown")

SECTION = """## Section {0}

This is the *first* paragraph of section **{0}** with `code`, a [link](https://example.com/{0} "Title") and an
![image](image-{0}.png). It has a second line, too, and a reference to [another page][page-{0}] &amp; more.

* First item with some text
* Second item with _emphasis_
    * Nested item {0}

1. One
2. Two

> A quote with **strong** text
> on two lines

    def example_{0}():
        return {0}

<div class="note">Some <b>HTML</b></div>

[page-{0}]: https://example.com/page/{0}

"""
EXTRA = """### Table {0} {{: #table-{0} }}

Name | Size
---- | ---:
a    | {0}
b    | `2`

Term {0}
:   Definition with a footnote[^{0}]

```python
print({0})
```

[^{0}]: The text of footnote {0}.

"""
TEXTS = {
    "comment": "Thanks, that works! I had to use `pip install -U` **first**, see [the docs](https://example.com/docs).",
    "page": "# Title\n\n" + "".join(SECTION.format(number) for number in range(6)),
    "book": "# Title\n\n" + "".join(SECTION.format(number) for number in range(200)),
    "plain": "\n\n".join(["Just some plain words without any marks, as in a letter to a friend. " * 6] * 30),
}
RICH = "[TOC]\n\n" + "".join(SECTION.format(number) + EXTRA.format(number) for number in range(6))


@pytest.fixture(params=[original, oxiport_markdown], ids=["original", "port"])
def module(request):
    return request.param


@pytest.mark.parametrize("name", TEXTS)
def test_markdown(benchmark, module, name):
    benchmark(module.markdown, TEXTS[name])


def test_markdown_extra(benchmark, module):
    benchmark(module.markdown, RICH, extensions=["extra", "toc"])


def test_markdown_highlighted(benchmark, module):
    pytest.importorskip("pygments")
    benchmark(module.markdown, RICH, extensions=["extra", "toc", "codehilite"])


def test_markdown_smarty(benchmark, module):
    benchmark(module.markdown, RICH, extensions=["extra", "smarty"])


def test_convert(benchmark, module):
    md = module.Markdown(extensions=["extra", "toc"])
    benchmark(lambda: md.reset().convert(RICH))


def test_new_object(benchmark, module):
    benchmark(lambda: module.Markdown(extensions=["extra", "toc"]).convert(TEXTS["comment"]))


def test_import(benchmark, module):
    command = [sys.executable, "-c", f"import {module.__name__}; {module.__name__}.markdown('*a*')"]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=20, warmup_rounds=2)
