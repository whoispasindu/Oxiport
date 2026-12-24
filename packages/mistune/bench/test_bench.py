"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_mistune

original = pytest.importorskip("mistune")

SECTION = """## Section {0}

This is the *first* paragraph of section **{0}** with `code`, a [link](https://example.com/{0} "Title") and an
![image](image-{0}.png). It has a second line, too, and a reference to [another page][page-{0}] &amp; more.

- First item with some text
- Second item with _emphasis_
  - Nested item {0}

1. One
2. Two

> A quote with **strong** text
> on two lines

```python
def example_{0}():
    return {0}
```

| Name | Size |
| ---- | ---: |
| a    | {0}  |

A note.[^{0}] ~~Old~~

[^{0}]: The text of footnote {0}.
[page-{0}]: https://example.com/page/{0}

"""
TEXTS = {
    "comment": "Thanks, that works! I had to use `pip install -U` **first**, see [the docs](https://example.com/docs).",
    "page": "# Title\n\n" + "".join(SECTION.format(number) for number in range(6)),
    "book": "# Title\n\n" + "".join(SECTION.format(number) for number in range(160)),
    "plain": "\n\n".join(["Just some plain words without any marks, as in a letter to a friend. " * 6] * 30),
}
PLUGINS = ["strikethrough", "footnotes", "table", "url", "task_lists", "def_list", "abbr", "math"]


@pytest.fixture(params=[original, oxiport_mistune], ids=["original", "port"])
def module(request):
    return request.param


@pytest.mark.parametrize("name", TEXTS)
def test_html(benchmark, module, name):
    def convert():
        for _ in range(rounds):
            module.html(TEXTS[name])

    rounds = 100 if name == "comment" else 1
    benchmark(convert)


def test_all_plugins(benchmark, module):
    benchmark(module.create_markdown(plugins=PLUGINS), TEXTS["page"])


def test_tokens(benchmark, module):
    benchmark(module.create_markdown(renderer="ast"), TEXTS["page"])


def test_parse_with_state(benchmark, module):
    benchmark(module.html.parse, TEXTS["page"])


def test_own_renderer(benchmark, module):
    class Renderer(module.HTMLRenderer):
        def heading(self, text, level, **attrs):
            return f'<h{level} class="title">{text}</h{level}>\n'

        def block_code(self, code, info=None):
            return f"<pre>{code}</pre>\n"

    benchmark(module.create_markdown(renderer=Renderer(), plugins=["table", "footnotes"]), TEXTS["page"])


def test_new_object(benchmark, module):
    def convert():
        for _ in range(100):
            module.create_markdown()(TEXTS["comment"])

    benchmark(convert)


def test_import(benchmark, module):
    code = f"import {module.__name__} as library; library.html('*a*')"
    benchmark.pedantic(subprocess.run, ([sys.executable, "-c", code],), {"check": True}, rounds=10)
