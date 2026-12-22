"""Compares the port with the original on random documents, dictionaries and options."""

from __future__ import annotations

import datetime
import decimal
import io
import random
from collections import OrderedDict, defaultdict
from collections.abc import Callable
from types import ModuleType
from typing import Any

import pytest

import oxiport_xmltodict as port

original = pytest.importorskip("xmltodict")

NAMES = ["a", "b", "c", "item", "ns:x", "x:y", "_z", "k-1", "p.q", "é"]
TEXTS = [
    *["1", "text", " padded ", "a\nb", "\r\n", "x\ry", "\t", "]]", ">", "'", '"', "\x7f", "\x85", "\xa0"],
    *["é", "日本語", "&amp;", "&lt;b&gt;", "&#65;", "&#x1F600;", "&#10;", "&#13;", "&quot;&apos;"],
]
EXTRAS = [
    *["<!--c-->", "<!-- x\r -->", "<?pi?>", "<?pi data?>", "<![CDATA[x<y&z]]>", "<![CDATA[]]>", "<![CDATA[ a\r\n]]>"],
    *["", " ", "\n  ", "\r\n"],
]
HEADS = [
    *["", "", "", "\ufeff", '<?xml version="1.0"?>', "<?xml version='1.0' encoding='UTF-8' standalone='no' ?>\n"],
    *["<!DOCTYPE a>", '<!DOCTYPE a [<!ENTITY e "x">]>', '<?xml version="1.0" encoding="latin-1"?>', "<!--top-->"],
]
MISTAKES = [
    "<",
    ">",
    "&",
    "]]>",
    "\x00",
    "\ufffe",
    "--",
    "<a>",
    "</a>",
    "&nbsp;",
    "&#0;",
    "=",
    "/",
    "<?xml?>",
    '"',
    "é",
]
KEYS = ["a", "b", "ns:x", "@id", "@x:y", "@xmlns", "@xmlns:x", "#text", "#comment", "é"]
SCALARS = [
    *["", "x", " a ", "a&b", "<b>", "\"'", '"', "\r\n", "\t", "é日本", "]]>", "x" * 300, "-", "a--b", "\x00", "\ud800"],
    *[None, 1, 0, 10**30, True, False, 1.5, 1e100, float("nan"), b"bytes", b"\xff", bytearray(b"b"), {1}, range(2)],
    *[decimal.Decimal("1.50"), datetime.date(2020, 1, 2), datetime.datetime(2020, 1, 2, 3)],
]


def element(rng: random.Random, depth: int = 0) -> str:
    name = rng.choice(NAMES)
    attributes = {rng.choice(NAMES): "".join(rng.choices(TEXTS, k=rng.randint(0, 3))) for _ in range(rng.randint(0, 2))}
    if depth == 0 or rng.random() < 0.1:
        attributes |= {"xmlns:ns": "http://a.b/", "xmlns:x": "urn:c"}
    if rng.random() < 0.1:
        attributes["xmlns"] = rng.choice(["http://a.b/", "u", ""])
    tag = name + "".join(f"{rng.choice([' ', chr(10)])}{k}='{v.replace(chr(39), '')}'" for k, v in attributes.items())
    if rng.random() < 0.15:
        return f"<{tag}/>"
    parts = []
    for _ in range(rng.randint(0, 5 if depth < 3 else 0)):
        parts += [rng.choice([rng.choice(TEXTS), rng.choice(EXTRAS)]), element(rng, depth + 1)]
    return f"<{tag}>{''.join(parts)}{rng.choice(TEXTS)}</{name}{rng.choice(['', ' '])}>"


def document(rng: random.Random) -> str:
    text = rng.choice(HEADS) + element(rng) + rng.choice(["", "", "\n", "<!--end-->"])
    if rng.random() < 0.2:
        at = rng.randrange(len(text))
        text = text[:at] + rng.choice(MISTAKES) + text[at + rng.randint(0, 2) :]
    return text


def value(rng: random.Random, depth: int = 0) -> Any:
    if depth > 3 or rng.random() < 0.4:
        return rng.choice(SCALARS if rng.random() < 0.3 else SCALARS[:12])
    if rng.random() < 0.7:
        keys = rng.sample(KEYS, rng.randint(0, 5))
        kind = rng.choice([dict, dict, dict, OrderedDict, lambda pairs: defaultdict(list, pairs)])
        return kind([(key, {"": "u", "n": "v"} if key == "@xmlns" else value(rng, depth + 1)) for key in keys])
    return rng.choice([list, tuple])(value(rng, depth + 1) for _ in range(rng.randint(0, 3)))


def pick(rng: random.Random, chances: dict[str, list[Any]]) -> dict[str, Any]:
    return {name: rng.choice(values) for name, values in chances.items() if rng.random() < 0.15}


def parse_options(rng: random.Random) -> dict[str, Any]:
    return pick(
        rng,
        {
            "xml_attribs": [True, False],
            "attr_prefix": ["", "!"],
            "cdata_key": ["t", "a"],
            "force_cdata": [True, ("a", "b"), lambda path, key, value: len(path) % 2],
            "cdata_separator": ["|", ""],
            "strip_whitespace": [False],
            "force_list": [True, ("a",), {"b"}, "ab", lambda path, key, value: len(path) % 2],
            "dict_constructor": [OrderedDict, lambda *pairs: defaultdict(list, *pairs)],
            "process_comments": [True],
            "process_namespaces": [True],
            "namespaces": [{"http://a.b/": "ab", "urn:c": None}, {"ns": "", "x": 5}],
            "namespace_separator": ["|", "/"],
            "item_depth": [1, 2],
            "encoding": ["utf-8", "latin-1"],
        },
    )


def unparse_options(rng: random.Random) -> dict[str, Any]:
    return pick(
        rng,
        {
            "pretty": [True, True, 1],
            "newl": ["\r\n", ""],
            "indent": ["  ", 2, -1],
            "full_document": [False],
            "short_empty_elements": [True],
            "encoding": ["latin-1", "UTF-8"],
            "attr_prefix": ["", "!"],
            "cdata_key": ["b"],
            "comment_key": ["a"],
            "expand_iter": ["li"],
            "namespaces": [{"ns": "N", "x": None}],
            "preprocessor": [lambda key, value: None if key == "b" else (key, value)],
        },
    )


def shape(tree: Any) -> Any:
    if isinstance(tree, dict):
        return type(tree), [(key, shape(item)) for key, item in tree.items()]
    return [shape(item) for item in tree] if isinstance(tree, list) else (type(tree), tree)


def outcome(call: Callable[..., Any], *arguments: Any, **options: Any) -> Any:
    try:
        return shape(call(*arguments, **options))
    except Exception as error:
        return type(error).__name__, str(error).replace("oxiport_xmltodict", "xmltodict")


def logged(module: ModuleType, options: dict[str, Any], source: Any) -> Any:
    log: list[str] = []

    def callback(path: Any, item: Any) -> bool:
        log.append(repr((path, item)))
        return len(log) < 5

    def postprocessor(path: Any, key: Any, item: Any) -> Any:
        log.append(repr((path, key, item)))
        return None if len(log) % 7 == 0 else (key, item)

    options = dict(options)
    if "item_depth" in options:
        options["item_callback"] = callback
    if options.pop("logs", False):
        options["postprocessor"] = postprocessor
    result = outcome(module.parse, source, **options)
    return result, log, source.tell() if isinstance(source, io.BytesIO) else None


@pytest.mark.parametrize("seed", range(40))
def test_parse(seed: int):
    rng = random.Random(seed)
    for _ in range(100):
        text = document(rng)
        options = parse_options(rng) | {"logs": rng.random() < 0.15}
        make: Any = rng.choice([str, str.encode, lambda text: io.BytesIO(text.encode())])
        ours, theirs = (logged(module, options, make(text)) for module in (port, original))
        assert ours == theirs, (text, options)


@pytest.mark.parametrize("seed", range(40))
def test_unparse(seed: int):
    rng = random.Random(seed)
    for _ in range(100):
        tree = {rng.choice(KEYS[:3]): value(rng)}
        options = unparse_options(rng)
        kind = rng.choice([None, None, io.StringIO, io.BytesIO])
        results = []
        for module in (port, original):
            output = kind() if kind else None
            result = outcome(module.unparse, tree, output, **options)
            results.append((result, output.getvalue() if output else None))
        assert results[0] == results[1], (tree, options)
