"""Compares the port with the original on random input."""

from __future__ import annotations

import random
import warnings

import pytest

import oxiport_idna
import oxiport_idna.codec
import oxiport_idna.compat

PIECES = [
    *"abcdefxyz0189ABXN-_ !.",
    "--",
    "xn--",
    "XN--",
    "..",
    "\u3002",
    "\uff0e",
    "\uff61",
    "\u00fc",
    "\u00df",
    "\u03c2",
    "\u0130",
    "\u212a",
    "\u00ad",
    "\uff21",
    "\u2488",
    "\ufdfa",
    "\u0301",
    "\u0308",
    "\u0327",
    "\u05d0",
    "\u05b4",
    "\u05f3",
    "\u0627",
    "\u0628",
    "\u0644",
    "\u064b",
    "\u0660",
    "\u06f0",
    "\u200c",
    "\u200d",
    "\u094d",
    "\u0915",
    "\u00b7",
    "l",
    "\u0375",
    "\u03b1",
    "\u30fb",
    "\u30a2",
    "\u4e00",
    "\u1100",
    "\u1161",
    "\u11a8",
    "\uac00",
    "\u0340",
    "\u0378",
    "\ud800",
    "\U0001e900",
    "\U00020000",
    "\U00031350",
    "\U000e0000",
    "\U0010ffff",
    "\x00",
    "\n",
    "\r",
]
LABELS = [
    "www",
    "example",
    "com",
    "xn--mnchen-3ya",
    "xn--e1afmkfd",
    "xn--p1ai",
    "xn--4dbrk0ce",
    "xn--mgbh0fb",
    "xn---bbk",
    "xn--abc-",
    "xn---",
    "xn--",
    "xn--zz",
    "XN--MNCHEN-3YA",
    "m\u00fcnchen",
    "\u05e9\u05dc\u05d5\u05dd",
    "\u0645\u062b\u0627\u0644",
    "a" * 63,
    "a" * 64,
    "\u00fc" * 57,
    "\u00fc" * 58,
    "123",
    "a1-b2",
]
ATTRIBUTES = ("code", "text", "codepoint", "position")


def text(rng: random.Random) -> str:
    def label() -> str:
        if rng.random() < 0.6:
            return rng.choice(LABELS)
        return "".join(rng.choice(PIECES) for _ in range(rng.randrange(8)))

    count = rng.choice([1, 1, 2, 2, 3, 4])
    if rng.random() < 0.03:
        count = rng.randrange(20, 90)
    result = rng.choice([".", ".", ".", "\u3002", ""]).join(label() for _ in range(count))
    if rng.random() < 0.1:
        result += "."
    if rng.random() < 0.05:
        result = result[: rng.randrange(len(result) + 1)]
    return result


def value(rng: random.Random) -> object:
    result = text(rng)
    kind = rng.random()
    if kind < 0.15:
        data = result.encode("utf-8", "surrogatepass")
        return bytearray(data) if kind < 0.05 else data
    return result


def describe(error: BaseException | None) -> object:
    if error is None:
        return None
    return (
        type(error).__name__,
        str(error).replace("oxiport_", ""),
        [getattr(error, name, None) for name in ATTRIBUTES],
        describe(error.__cause__),
        describe(error.__context__),
    )


def outcome(function, *arguments):
    with warnings.catch_warnings(record=True) as seen:
        warnings.simplefilter("always")
        try:
            result = function(*arguments)
            found = ("result", type(result).__name__, result)
        except Exception as error:
            found = ("error", describe(error))
    return found, [(warning.category, str(warning.message)) for warning in seen]


def call(rng: random.Random) -> tuple[str, str, tuple]:
    def flags(count: int) -> list[bool]:
        return [rng.random() < 0.3 for _ in range(count)]

    name = rng.choice(["encode", "decode", "alabel", "ulabel", "check_label", "uts46_remap", "check_bidi"])
    if name == "encode":
        arguments = (value(rng), *flags(3), rng.random() < 0.02)
    elif name == "decode":
        arguments = (value(rng), *flags(4))
    elif name == "uts46_remap":
        arguments = (text(rng), *flags(1), rng.random() < 0.02)
    elif name == "check_bidi":
        arguments = (text(rng), *flags(1))
    else:
        arguments = (value(rng),)
    return "core", name, arguments


def codec_call(rng: random.Random) -> tuple[str, str, tuple]:
    if rng.random() < 0.5:
        return "compat", "ToASCII", (value(rng),)
    name = rng.choice(["encode", "decode"])
    data = text(rng) if name == "encode" else text(rng).encode("utf-8", "surrogatepass")
    return "codec", name, (data,)


def run(module, where: str, name: str, arguments: tuple) -> object:
    if where == "codec":
        return outcome(getattr(module.codec.Codec(), name), *arguments)
    return outcome(getattr(getattr(module, where), name), *arguments)


@pytest.mark.parametrize("seed", range(4))
def test_random_calls(original, seed: int):
    rng = random.Random(seed)
    for number in range(5000):
        where, name, arguments = codec_call(rng) if number % 10 == 0 else call(rng)
        expected = run(original, where, name, arguments)
        assert run(oxiport_idna, where, name, arguments) == expected, (where, name, ascii(arguments))


def test_incremental(original):
    rng = random.Random(7)
    for _ in range(1500):
        data = text(rng)
        cuts = sorted(rng.randrange(len(data) + 1) for _ in range(2))
        parts = [data[: cuts[0]], data[cuts[0] : cuts[1]], data[cuts[1] :]]

        def stream(module, kind: str, parts: list) -> list:
            coder = getattr(module.codec, kind)()
            method = coder.encode if kind == "IncrementalEncoder" else coder.decode
            return [outcome(method, part, number == 2) for number, part in enumerate(parts)]

        assert stream(oxiport_idna, "IncrementalEncoder", parts) == stream(original, "IncrementalEncoder", parts)
        octets = [part.encode("utf-8", "surrogatepass") for part in parts]
        assert stream(oxiport_idna, "IncrementalDecoder", octets) == stream(original, "IncrementalDecoder", octets)
