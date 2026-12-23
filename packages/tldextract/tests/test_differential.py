"""Compares the port with the original on random URLs and random suffix lists."""

from __future__ import annotations

import random
from pathlib import Path
from typing import Any

import pytest

import oxiport_tldextract as port

original = pytest.importorskip("tldextract")

WORDS = [
    "www",
    "a",
    "EXAMPLE",
    "xn--85x722f",
    "xn--",
    "xn--a",
    "xn--é",
    "食狮",
    "straße",
    "ΣΑΣ",
    "",
    "*",
    "1",
    "-",
    "xn--zz-",
]
SOUP = [
    *"ab01.:/@?#[]!* \t\x1c\x85\xa0\u3002\uff0e\uff61éİΣфXN-",
    "//",
    "://",
    "http://",
    "xn--",
    "com",
    ".uk",
    "\ud800",
]
RULES = ["a", "b", "c", "*", "!a", "!рф", "рф", "xn--p1ai", "!xn--p1ai", "食", "A", "xn--", "", "xn--a", "ß"]
BEFORE = ["", "", "http://", "//", "ftp+x://", "ht_tp://", "://", "http://u:p@", "u@v@"]
AFTER = ["", "", ":80", "/a//b", "?q=http://x.com", "#f", " ", "."]


def ascii_name(label: str) -> str:
    return label if label.isascii() else "xn--" + label.encode("punycode").decode()


def host(rng: random.Random, suffixes: list[str]) -> str:
    suffix = rng.choice(suffixes).lstrip("!").replace("*", rng.choice(WORDS))
    if rng.random() < 0.3:
        suffix = ".".join(map(ascii_name, suffix.split(".")))
    if rng.random() < 0.2:
        suffix = suffix.upper()
    return ".".join([*rng.choices(WORDS, k=rng.randrange(4)), suffix])


def address(rng: random.Random) -> str:
    if rng.random() < 0.5:
        return ".".join(
            rng.choices(["0", "1", "01", "255", "256", "99", "٣"], [5, 5, 1, 5, 1, 5, 1], k=rng.choice([3, 4, 4, 5]))
        )
    groups = rng.choices(
        ["0", "ffff", "AbCd", "12345", "", "1.2.3.4", "%1"], [9, 9, 9, 1, 3, 1, 1], k=rng.choice([3, 7, 8, 8, 9])
    )
    return f"[{':'.join(groups)}{rng.choice([']', ']', ']:80', ''])}"


def result(tool: Any, url: str, with_private: Any) -> Any:
    try:
        found = tool(url, include_psl_private_domains=with_private)
    except Exception as error:
        return type(error).__name__, str(error)
    return repr(found), vars(found), found.fqdn, found.ipv4, found.ipv6, found.top_domain_under_registry_suffix


@pytest.mark.parametrize("seed", range(4))
def test_urls(seed: int):
    rng = random.Random(seed)
    options = {"cache_dir": None, "suffix_list_urls": (), "include_psl_private_domains": bool(seed % 2)}
    ours, theirs = port.TLDExtract(**options), original.TLDExtract(**options)
    assert sorted(ours.tlds) == sorted(theirs.tlds)
    lists = [ours._extractor.public_tlds, ours._extractor.private_tlds]
    lists.append([suffix for suffix in sum(lists, []) if not suffix.isascii() or suffix[0] in "*!"])
    for _ in range(3000):
        kind = rng.randrange(5)
        if kind == 0:
            url = "".join(rng.choices(SOUP, k=rng.randrange(12)))
        else:
            url = rng.choice(BEFORE) + (address(rng) if kind == 1 else host(rng, rng.choice(lists))) + rng.choice(AFTER)
        with_private = rng.choice([None, True, False])
        assert result(ours, url, with_private) == result(theirs, url, with_private), (url, with_private)


@pytest.mark.parametrize("seed", range(4))
def test_suffix_lists(seed: int, tmp_path: Path):
    rng = random.Random(seed)
    path = tmp_path / "rules.dat"

    def rules(count: int) -> list[str]:
        return [".".join(rng.choices(RULES, k=rng.randrange(1, 4))) for _ in range(rng.randrange(count))]

    for _ in range(40):
        text = "\n".join([*rules(7), "// ===BEGIN PRIVATE DOMAINS===", *rules(5)])
        path.write_text(text, encoding="utf-8")
        options = {"cache_dir": None, "suffix_list_urls": [path.as_uri()], "extra_suffixes": rules(3)}
        ours, theirs = port.TLDExtract(**options), original.TLDExtract(**options)
        for _ in range(60):
            url = ".".join(rng.choices([*RULES, "X", "РФ"], k=rng.randrange(1, 6)))
            with_private = rng.choice([None, True, False])
            context = (text, options["extra_suffixes"], url, with_private)
            assert result(ours, url, with_private) == result(theirs, url, with_private), context
