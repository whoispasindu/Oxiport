"""Compares the port with the original on random pages and random options."""

from __future__ import annotations

import random
from typing import Any

import pytest
from lxml import html

import oxiport_trafilatura as port

original = pytest.importorskip("trafilatura")

WORDS_TEXT = """
The quick fox jumps in 2026, costs $5 a_b *star* `tick` [x] (y) R&amp;D &amp;lt;i&amp;gt; naïve 東京 Straße
Привет! share: e-mail Facebook # - 1. 2) > + &nbsp; \u200c |pipe| {json} print ' " \\(x+1\\) &#8203; Comments © ~ ~
"""
WORDS = WORDS_TEXT.split()
TAGS_TEXT = """
p p p p div div div ul ol dl table blockquote pre h1 h2 h3 article section main aside footer nav figure span a a
b i em strong u sub sup code del img br hr noscript details summary form select iframe video math font center
"""
TAGS = TAGS_TEXT.split()
CHILDREN = {
    "ul": ["li"],
    "ol": ["li"],
    "dl": ["dt", "dd"],
    "table": ["tr", "tr", "thead", "tbody", "caption"],
    "thead": ["tr"],
    "tbody": ["tr"],
    "tr": ["td", "th"],
    "select": ["option"],
}
CLASSES_TEXT = """
article-content post-body entry-content content main story comments comment comment-body sidebar menu share
related widget hidden caption cookie-banner language-python highlight author tags post__content byline bottom
infinite-scroll
"""
CLASSES = CLASSES_TEXT.split()
ATTRIBUTES = [
    'role="navigation"',
    'role="presentation"',
    'style="display:none"',
    'aria-hidden="true"',
    'itemprop="articleBody"',
    'colspan="2"',
    'colspan="x"',
    'rowspan="3"',
    'title="a &lt;title&gt;"',
    'lang="en"',
]
LINKS = ["/x", "https://example.org/a b(c)", "#top", "", "mailto:a@b.c", "../y?z=1&amp;q=2", "http://[bad"]
IMAGES = ["/a.jpg", "https://e.org/b.PNG?x=1", "blank.gif", "data:image/gif;base64,xx", "a.webp 1x, b.webp 2x", "x.svg"]
FORMATS = ["txt", "txt", "markdown", "markdown", "csv", "json", "html", "xml", "xmltei"]


def text(rng: random.Random) -> str:
    count = rng.choice([0, 0, 1, 3, 12, 30, 90])
    return rng.choice(["", " ", "\n  "]) + " ".join(rng.choices(WORDS, k=count)) + rng.choice(["", ".", "\n", " "])


def attributes(rng: random.Random, tag: str) -> str:
    found = []
    if rng.random() < 0.3:
        found.append(f'{rng.choice(["class", "class", "id"])}="{" ".join(rng.choices(CLASSES, k=rng.randint(1, 2)))}"')
    if rng.random() < 0.1:
        found.append(rng.choice(ATTRIBUTES))
    if tag == "a":
        found.append(f'href="{rng.choice(LINKS)}"')
    if tag == "img":
        names = rng.sample(["src", "data-src", "srcset", "alt", "title"], rng.randrange(5))
        found += [f'{name}="{rng.choice(IMAGES)}"' for name in names]
    return "".join(f" {item}" for item in found)


def element(rng: random.Random, tag: str, depth: int) -> str:
    if tag in ("img", "br", "hr"):
        return f"<{tag}{attributes(rng, tag)}>"
    content = text(rng)
    for _ in range(rng.choice([0, 1, 1, 2, 4]) if depth else 0):
        content += element(rng, rng.choice(CHILDREN.get(tag, TAGS)), depth - 1) + rng.choice(["", text(rng)])
    return f"<{tag}{attributes(rng, tag)}>{content}</{tag}>"


def page(rng: random.Random) -> str:
    body = "".join(element(rng, rng.choice(TAGS), rng.randrange(6)) for _ in range(rng.choice([1, 3, 8])))
    if rng.random() < 0.5:
        body = f"<article>{''.join(f'<p>{text(rng)}</p>' for _ in range(8))}{body}</article>{element(rng, 'div', 3)}"
    return f"<html><head><title>A title</title></head><body{attributes(rng, 'body')}>{body}</body></html>"


def options(rng: random.Random) -> dict[str, Any]:
    found: dict[str, Any] = {"output_format": rng.choice(FORMATS)}
    for name in ("fast", "favor_precision", "favor_recall", "deduplicate"):
        if rng.random() < 0.15:
            found[name] = True
    for name in ("include_links", "include_images", "include_tables", "include_comments", "include_formatting"):
        if rng.random() < 0.4:
            found[name] = rng.random() < 0.5
    if rng.random() < 0.5:
        found["url"] = "https://site.example/folder/page.html"
    return found


def dump(tree: Any) -> Any:
    if tree is None:
        return None
    return type(tree), tree.tail, [(node.tag, node.text, node.tail, node.attrib.items()) for node in tree.iter()]


def result(module: Any, function: str, content: Any, arguments: dict[str, Any]) -> Any:
    try:
        found = getattr(module, function)(content, **arguments)
    except Exception as error:
        return type(error).__name__, str(error)
    if function == "extract" or found is None:
        return found
    return [
        dump(value) if "body" in name else value for name, value in ((n, getattr(found, n)) for n in found.__slots__)
    ]


@pytest.mark.parametrize("seed", range(6))
def test_pages(seed: int):
    rng = random.Random(seed)
    for _ in range(80):
        content, arguments = page(rng), options(rng)
        function = "extract"
        if rng.random() < 0.3:
            function, arguments["output_format"] = "bare_extraction", "python"
        if rng.random() < 0.2:
            content = html.fromstring(content)
        ours, theirs = (result(module, function, content, arguments) for module in (port, original))
        assert ours == theirs, (function, arguments, content)
