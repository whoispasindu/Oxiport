"""Compares the port with the original on random texts."""

from __future__ import annotations

import random
import re
from types import ModuleType
from typing import Any

import pytest

import oxiport_linkify_it as port

SCHEMES = ["http://", "https:", "ftp://", "mailto:", "//", "://", "HTTP://", "httpſ://", "maİlto:", "skype:", "@"]
HOSTS = [
    "a",
    "ab",
    "com",
    "org",
    "de",
    "co",
    "xn--",
    "xn--p1ai",
    "XN--80AK",
    "рф",
    "РФ",
    "localhost",
    "LOCALHOſT",
    "www.",
    "a-b",
    "a---b",
    "1",
    "1.1.1.1",
    "256",
    "01",
    "İ",
    "ſ",
    "K",
    "中国",
    "😀",
    "a" * 63,
    "a" * 64,
]
PUNCT = [".", ".", ".", "..", "-", "--", "---", "_", ":", "/", "?", "#", "@", "!", ",", ";", "'", '"', "(", ")"]
MARKS = ["[", "]", "{", "}", "<", ">", "｜", "|", "$", "+", "=", "^", "`", "~", "&", "%", "*", "\\", "。", "—"]
SPACE = [" ", " ", "\n", "\t", "\r\n", "\x00", "\x7f", "\x85", "\xa0", "\u2003", "\u3000", "\u200b", "\ud800"]
MORE = [":80", ":65535", ":65536", ":123456", "user:pass@", "u@", "a.b+c@", "/path", "?q=1", "(x)", "[y]", ".-", "１２"]
PIECES = [*SCHEMES, *HOSTS, *HOSTS, *PUNCT, *PUNCT, *MARKS, *SPACE, *MORE]
TLDS = ["com", "myroot", "рф", "РФ", "c", "co", "x-y", "XN", "xn--p1ai", "中国", "k", "s", "a.b", "a|b"]
ALIASES = ["skype:", "my:", "@", "KK:", "a.b:", "x-y:", "[z]", "w+"]


def random_text(source: random.Random) -> str:
    if source.random() < 0.6:
        return "".join(source.choice(PIECES) for _ in range(source.choice([1, 2, 3, 5, 8, 15, 30])))
    words = []
    for _ in range(source.randrange(1, 6)):
        word = source.choice(SCHEMES) if source.random() < 0.4 else ""
        word += ".".join(source.choice(HOSTS) for _ in range(source.choice([1, 2, 2, 3, 12])))
        word += "".join(source.choice(PIECES) for _ in range(source.choice([0, 0, 1, 4])))
        words.append(word)
    text = source.choice([" ", ", ", ""]).join(words)
    if source.random() < 0.2:
        text = text[: source.randrange(len(text) + 1)]
    return text


def shown(value: Any) -> Any:
    if isinstance(value, list):
        return [shown(each) for each in value]
    return list(vars(value).items()) if type(value).__name__ == "Match" else value


@pytest.mark.parametrize("seed", range(40))
def test_random_texts(original: ModuleType, seed: int):
    source = random.Random(seed)
    options = {
        name: source.random() < 0.5
        for name in ("fuzzy_link", "fuzzy_email", "fuzzy_ip", "---")
        if source.random() < 0.3
    }
    both = [original.LinkifyIt(options=dict(options)), port.LinkifyIt(options=dict(options))]
    if source.random() < 0.3:
        tlds = [source.choice(TLDS) for _ in range(source.randrange(1, 5))]
        keep = source.random() < 0.5
        both = [linkify.tlds(tlds, keep) for linkify in both]
    if source.random() < 0.3:
        name, target = source.choice(ALIASES), source.choice(["http:", "//", "mailto:"])
        both = [linkify.add(name, target) for linkify in both]
    one, other = both
    for _ in range(250):
        text = random_text(source)
        for method in ("pretest", "test", "match", "match_at_start"):
            expected, found = (shown(getattr(linkify, method)(text)) for linkify in (one, other))
            assert expected == found, (seed, method, ascii(text), options)
        start = re.search(":|//", text)
        if start:
            rest = text[max(0, start.start() - source.randrange(8)) :]
            assert shown(one.match_at_start(rest)) == shown(other.match_at_start(rest)), (seed, ascii(rest))
