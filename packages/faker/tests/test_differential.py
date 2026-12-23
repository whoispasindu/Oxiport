"""Every provider method in every language against the original: value, type and state of the random numbers."""

from __future__ import annotations

import enum
import functools
import re
import types
import warnings

import pytest

import oxiport_faker

original = pytest.importorskip("faker")
freezegun = pytest.importorskip("freezegun")

from faker.config import AVAILABLE_LOCALES  # noqa: E402

#: Contents of archives and images hold the time of day, or take too long to make in every language.
SKIPPED = {"seed", "seed_instance", "seed_locale", "add_provider", "set_formatter", "zip", "tar", "image"}
SLOW = {"profile", "simple_profile", "time_series", "binary", "json", "json_bytes", "fixed_width", "xml"}


class Colour(enum.Enum):
    RED = 1
    BLUE = 2


ARGUMENTS = {"enum": (Colour,), "binary": (40,)}


def outcome(call):
    try:
        value = call()
        if isinstance(value, (types.GeneratorType, map, filter)):
            value = list(value)
    except Exception as error:
        return "error", type(error).__name__, str(error).replace("oxiport_faker", "faker")
    text = re.sub(r"0x[0-9A-Fa-f]{6,}", "0x", repr(value).replace("oxiport_faker", "faker"))
    return type(value).__name__, text


def call_of(fake, name, arguments):
    return getattr(fake, name)(*arguments)


@pytest.mark.parametrize("locale", sorted(AVAILABLE_LOCALES))
def test_every_method(locale):
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        theirs, ours = original.Faker(locale), oxiport_faker.Faker(locale)
    with warnings.catch_warnings(), freezegun.freeze_time("2026-03-04 05:06:07"):
        warnings.simplefilter("ignore")
        theirs.seed_instance(11)
        ours.seed_instance(11)
        skipped = SKIPPED if locale == "en_US" else SKIPPED | SLOW
        generator = theirs.factories[0]
        names = [name for name in dir(generator) if not name.startswith("_") and name not in skipped]
        different = []
        for name in names:
            if not callable(getattr(generator, name)):
                continue
            arguments = ARGUMENTS.get(name, ())
            expected, result = (outcome(functools.partial(call_of, fake, name, arguments)) for fake in (theirs, ours))
            if result != expected or ours.random.getstate() != theirs.random.getstate():
                different.append((name, expected, result))
                ours.random.setstate(theirs.random.getstate())
        assert not different
