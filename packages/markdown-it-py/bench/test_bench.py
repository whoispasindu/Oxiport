"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_markdown_it

original = pytest.importorskip("markdown_it")

SECTION = """## Section {0}

This is the *first* paragraph of section **{0}** with `code`, a [link](https://example.com/{0} "Title") and an
![image](image-{0}.png). It has a second line, too, and a reference to [another page][page-{0}] &amp; more -- (c)...

- First item with some text
- Second item with _emphasis_
  - Nested item {0}

1. One
2. Two

> A "quote" with **strong** text
> on two lines

```python
def example_{0}():
    return {0}
```

| Name | Size |
| ---- | ---: |
| a    | {0}  |

[page-{0}]: https://example.com/page/{0}

"""
TEXTS = {
    "comment": "Thanks, that works! I had to use `pip install -U` **first**, see [the docs](https://example.com/docs).",
    "page": "# Title\n\n" + "".join(SECTION.format(number) for number in range(6)),
    "book": "# Title\n\n" + "".join(SECTION.format(number) for number in range(160)),
    "plain": "\n\n".join(["Just some plain words without any marks, as in a letter to a friend. " * 6] * 30),
}


@pytest.fixture(params=[original, oxiport_markdown_it], ids=["original", "port"])
def module(request):
    return request.param


def run(benchmark, function, text):
    rounds = 100 if len(text) < 1000 else 1

    def convert():
        for _ in range(rounds):
            function(text)

    benchmark(convert)


@pytest.mark.parametrize("name", TEXTS)
def test_render(benchmark, module, name):
    run(benchmark, module.MarkdownIt().render, TEXTS[name])


@pytest.mark.parametrize("name", ["comment", "page"])
def test_parse(benchmark, module, name):
    run(benchmark, module.MarkdownIt().parse, TEXTS[name])


def test_render_inline(benchmark, module):
    run(benchmark, module.MarkdownIt().renderInline, TEXTS["comment"])


def test_typographer(benchmark, module):
    md = module.MarkdownIt("default", {"typographer": True})
    run(benchmark, md.render, TEXTS["page"])


def test_highlight(benchmark, module):
    md = module.MarkdownIt("commonmark", {"highlight": lambda code, lang, attrs: ""})
    run(benchmark, md.render, TEXTS["page"])


def test_own_render_rule(benchmark, module):
    md = module.MarkdownIt()
    md.add_render_rule("link_open", lambda self, tokens, idx, options, env: self.renderToken(tokens, idx, options, env))
    run(benchmark, md.render, TEXTS["page"])


def test_gfm_like(benchmark, module):
    pytest.importorskip("linkify_it")
    run(benchmark, module.MarkdownIt("gfm-like").render, TEXTS["page"])


def test_new_object(benchmark, module):
    def convert():
        for _ in range(20):
            module.MarkdownIt().render(TEXTS["comment"])

    benchmark(convert)


def test_import(benchmark, module):
    code = f"import {module.__name__} as library; library.MarkdownIt().render('*a*')"
    benchmark.pedantic(subprocess.run, ([sys.executable, "-c", code],), {"check": True}, rounds=10)
