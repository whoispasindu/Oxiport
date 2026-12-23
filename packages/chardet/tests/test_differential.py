"""Compares the port with the original on random text, bytes and options."""

from __future__ import annotations

import random
import warnings
from typing import Any

import pytest

import oxiport_chardet as port
from oxiport_chardet.registry import REGISTRY

original = pytest.importorskip("chardet")

NAMES = sorted(REGISTRY)
SENTENCES = [
    "The quick brown fox jumps over the lazy dog, again and again.",
    "Le cœur déçu mais l'âme plutôt naïve, Louÿs rêva de crapaüter en canoë.",
    "Zwölf Boxkämpfer jagen Viktor quer über den großen Sylter Deich.",
    "El pingüino Wenceslao hizo kilómetros bajo exhaustiva lluvia y frío; ¿añoraba?",
    "Příliš žluťoučký kůň úpěl ďábelské ódy.",
    "Pchnąć w tę łódź jeża lub ośm skrzyń fig.",
    "Árvíztűrő tükörfúrógép, jó foxim és don Quijote húszwattos lámpánál ülve.",
    "Съешь же ещё этих мягких французских булок, да выпей чаю.",
    "Жебракують філософи при ґанку церкви в Гадячі, ще й шатро їхнє п'яне знаємо.",
    "Ξεσκεπάζω την ψυχοφθόρα βδελυγμία, και μετά πηγαίνω σπίτι.",
    "Pijamalı hasta yağız şoföre çabucak güvendi.",
    "דג סקרן שט בים מאוכזב ולפתע מצא חברה.",
    "نص حكيم له سر قاطع وذو شأن عظيم مكتوب على ثوب أخضر.",
    "เป็นมนุษย์สุดประเสริฐเลิศคุณค่า กว่าบรรดาฝูงสัตว์เดรัจฉาน",
    "これは日本語の文章です。東京は大きい都市で、カタカナもあります。",
    "ｱｲｳｴｵ 半角カナ",
    "我能吞下玻璃而不伤身体。今天的天气很好。",
    "我能吞下玻璃而不傷身體。今天的天氣很好。",
    "나는 유리를 먹을 수 있어요. 그래도 아프지 않아요.",
    "Tôi có thể ăn thủy tinh mà không hại gì.",
    "0123456789 +-*/ ~{} ~~ +AGE- a+b",
    "",
]
ENCODINGS = NAMES + ["utf-8"] * 10
DECLARATIONS = [
    '<?xml version="1.0" encoding="{}"?>',
    "<meta charset={}>",
    '<!-- <meta charset="x"> --><META http-equiv="Content-Type" content="text/html; charset={}">',
    "# -*- coding: {} -*-\n",
    "#!/usr/bin/python\n# vim: set fileencoding={} :\n",
]
STARTS = [
    b"\xef\xbb\xbf",
    b"\xff\xfe",
    b"\xfe\xff",
    b"\xff\xfe\0\0",
    b"\x89PNG\r\n\x1a\n",
    b"PK\x03\x04",
    b"%PDF-",
    b"\0",
]


def text(chance: random.Random) -> str:
    sentence = chance.choice(SENTENCES)
    words = sentence.split()
    if chance.random() < 0.3:
        words = words[: chance.randrange(1, 4)]
    return " ".join(words * chance.choice([1, 1, 1, 2, 5, 40]))


def data(chance: random.Random) -> bytes:
    found = bytearray(text(chance).encode(chance.choice(ENCODINGS), "ignore"))
    if chance.random() < 0.2:
        found += text(chance).encode(chance.choice(ENCODINGS), "ignore")
    if chance.random() < 0.3:
        found[:0] = chance.choice(DECLARATIONS).format(chance.choice(NAMES)).encode()
    if chance.random() < 0.1:
        found[:0] = chance.choice(STARTS)
    for _ in range(chance.choice([0, 0, 0, 1, 3])):
        place = chance.randrange(len(found) + 1)
        found[place : place + chance.randrange(2)] = bytes([chance.randrange(256)])
    if chance.random() < 0.02:
        found *= 300_000 // (len(found) + 1) + 1
    return bytes(found)


def options(chance: random.Random) -> dict[str, Any]:
    found: dict[str, Any] = {}
    if chance.random() < 0.5:
        return found
    if chance.random() < 0.3:
        found["encoding_era"] = chance.randrange(64)
    for name in ("include_encodings", "exclude_encodings"):
        if chance.random() < 0.3:
            found[name] = chance.sample(NAMES, chance.choice([1, 2, 5, 30]))
    for name in ("no_match_encoding", "empty_input_encoding"):
        if chance.random() < 0.1:
            found[name] = chance.choice(NAMES)
    if chance.random() < 0.2:
        found["max_bytes"] = chance.choice([1, 2, 10, 100, 5000])
    if chance.random() < 0.3:
        found["prefer_superset"] = True
    if chance.random() < 0.2:
        found["compat_names"] = False
    return found


def result(module: Any, kind: str, value: bytes, arguments: dict[str, Any]) -> tuple[Any, list[str]]:
    if "encoding_era" in arguments:
        arguments = {**arguments, "encoding_era": module.EncodingEra(arguments["encoding_era"])}
    with warnings.catch_warnings(record=True) as raised:
        warnings.simplefilter("always")
        if kind == "detector":
            detector = module.UniversalDetector(**arguments)
            for start in range(0, len(value), 1000):
                detector.feed(value[start : start + 1000])
            found = detector.close()
        else:
            found = getattr(module, kind)(value, **arguments)
    return found, [str(warning.message) for warning in raised]


@pytest.mark.parametrize("seed", range(8))
def test_random(seed: int):
    chance = random.Random(seed)
    for _ in range(500):
        value, arguments = data(chance), options(chance)
        kind = chance.choice(["detect", "detect", "detect_all", "detector"])
        assert result(port, kind, value, arguments) == result(original, kind, value, arguments), (
            kind,
            value,
            arguments,
        )
