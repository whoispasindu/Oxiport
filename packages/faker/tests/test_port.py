"""What the Rust code must not change: overrides, replaced methods, odd arguments, errors and state."""

from __future__ import annotations

import copy
import pickle
import random
import sys
import threading
import time
import warnings
from collections import OrderedDict
from unittest import mock

import pytest

import oxiport_faker
from oxiport_faker import Faker, _plain
from oxiport_faker._live import NOT_MINE, rust
from oxiport_faker.providers import BaseProvider, DynamicProvider
from oxiport_faker.providers.lorem import Provider as Lorem
from oxiport_faker.utils import checksums, distribution, loading
from oxiport_faker.utils import text as slugs


def seeded(*args, seed: int = 4, **kwargs) -> Faker:
    fake = Faker(*args, **kwargs)
    fake.seed_instance(seed)
    return fake


def plainly(call, fake: Faker):
    """What `call` gives when the Rust code takes no part, and the state it leaves."""
    state = fake.random.getstate()
    result = call()
    after = fake.random.getstate()
    fake.random.setstate(state)
    with mock.patch.object(type(fake.random), "getrandbits", type(fake.random).getrandbits, create=False):
        fake.random.marker = None
        try:
            expected = call()
        finally:
            del fake.random.marker
    assert fake.random.getstate() == after
    return result, expected


CALLS = {
    "name": (),
    "address": (),
    "text": (),
    "paragraphs": (),
    "word": (),
    "random_int": (3, 90, 7),
    "random_digit_or_empty": (),
    "randomize_nb_elements": (50,),
    "numerify": ("#%$!@ é",),
    "lexify": ("??", "é€😀"),
    "hexify": ("^^^^", True),
    "random_element": (OrderedDict(a=0.2, b=3, c=1),),
    "random_elements": (list(range(400)), 30, True),
    "random_sample": (tuple(range(20)), 8),
    "ipv4": (),
}


@pytest.mark.parametrize("name", CALLS)
def test_same_as_the_python_code(name):
    fake = seeded("en_US")
    for _ in range(20):
        result, expected = plainly(lambda: getattr(fake, name)(*CALLS[name]), fake)
        assert result == expected


@pytest.mark.parametrize(
    ("method", "arguments"),
    [
        ("numerify", ("##",)),
        ("lexify", ("??", "ab", "?")),
        ("word", (None,)),
        ("words", (3, None)),
        ("sentence", (6, True, None)),
        ("sentences", (2, None)),
        ("paragraph", (3, True, None)),
        ("text", (200, None)),
    ],
)
def test_rust_takes_part(method, arguments):
    provider = seeded().provider("faker.providers.lorem")
    assert getattr(rust, method)(provider, *arguments) is not NOT_MINE


class Fixed(BaseProvider):
    def random_digit(self):
        return 7


def test_overridden_method_is_used():
    fake = seeded()
    fake.add_provider(Fixed)
    assert fake.numerify("####") == "7777"


@pytest.mark.parametrize(
    ("method", "call", "expected"),
    [
        ("random_element", lambda fake: fake.lexify("???"), "zzz"),
        ("random_elements", lambda fake: fake.random_element("abc"), "z"),
        ("random_choices", lambda fake: fake.words(2), ["z"]),
    ],
)
def test_method_replaced_on_the_class(method, call, expected):
    with mock.patch.object(BaseProvider, method, return_value="z" if method == "random_element" else ["z"]):
        assert call(seeded()) == expected


def test_method_replaced_on_one_provider():
    fake = seeded()
    provider = fake.provider("faker.providers.lorem")
    with mock.patch.object(provider, "random_digit", return_value=3):
        assert provider.numerify("##") == "33"


@pytest.mark.parametrize("name", ["word_list", "word_connector", "sentence_punctuation"])
def test_lorem_attribute_that_changes_on_every_read(name):
    values = {"word_list": [("a",), ("b",)], "word_connector": [" ", "-"], "sentence_punctuation": [".", "!"]}[name]

    class Changing(type(Faker().provider("faker.providers.lorem"))):
        reads = 0

    def read(self):
        type(self).reads += 1
        return values[type(self).reads % 2]

    setattr(Changing, name, property(read))
    fake = seeded()
    fake.add_provider(Changing)

    def paragraph():
        Changing.reads = 0
        return fake.paragraph(nb_sentences=4), Changing.reads

    result, expected = plainly(paragraph, fake)
    assert result == expected


def test_replaced_random_method():
    fake = seeded()
    fake.random.choice = lambda sequence: sequence[0]
    assert fake.random_element("xyz") == "x"
    assert fake.lexify("??", "qr") == "qq"


class Other(random.Random):
    def random(self):
        return 0.0


def test_random_subclass():
    fake = Faker()
    fake.random = Other(1)
    assert fake.random_choices("abc", 4) == ["a"] * 4


def test_replaced_distribution():
    fake = seeded()
    with mock.patch("oxiport_faker.providers.choices_distribution", return_value=["q"]):
        assert fake.random_element("abc") == "q"
        assert fake.word() == "q"


def test_dictionary_changed_after_it_was_used():
    fake = seeded(use_weighting=False)
    elements = OrderedDict(a=1, b=1)
    fake.random_elements(elements, 1)
    elements["c"] = 1
    result, expected = plainly(lambda: fake.random_elements(elements, 1, unique=True, use_weighting=False), fake)
    assert result == expected


def test_not_implemented_as_an_element():
    assert seeded().random_element((NotImplemented,)) is NotImplemented


@pytest.mark.parametrize(
    ("call", "error"),
    [
        (lambda fake: fake.random_int(5, 1), ValueError),
        (lambda fake: fake.random_element(()), IndexError),
        (lambda fake: fake.random_elements({"a": 1}), ValueError),
        (lambda fake: fake.random_elements("ab", 3, unique=True), ValueError),
        (lambda fake: fake.text(4), ValueError),
        (lambda fake: fake.words(2, []), IndexError),
        (lambda fake: fake.parse("{{ nothing }}"), AttributeError),
        (lambda fake: fake.parse("{{ name:nothing }}"), AttributeError),
        (lambda fake: fake.numerify(5), TypeError),
    ],
)
def test_errors(call, error):
    with pytest.raises(error):
        call(seeded())


def test_unknown_argument_group_keeps_its_cause():
    with pytest.raises(AttributeError, match="Unknown argument group 'none'") as caught:
        seeded().parse("{{ name:none }}")
    assert isinstance(caught.value.__context__, KeyError)


@pytest.mark.parametrize("text", ["{{ñame}}", "{{name\u00a0}}", "é{{name}}😀{{{city}}}", "{{name}", "\udcff{{name}}"])
def test_parse_of_unusual_text(text):
    fake = seeded()
    try:
        result, expected = plainly(lambda: fake.parse(text), fake)
    except AttributeError as error:
        assert "Unknown formatter" in str(error)
    else:
        assert result == expected


def test_parse_of_unpaired_surrogate_from_a_method():
    class Odd(BaseProvider):
        def odd(self):
            return "\udcff"

    fake = seeded()
    fake.add_provider(Odd)
    assert fake.parse("a{{odd}}b{{odd}}c") == "a\udcffb\udcffc"


class Loop(BaseProvider):
    def loop(self):
        return self.generator.parse("{{loop}}")


@pytest.mark.parametrize("limit", [1000, 100_000])
def test_token_that_names_itself(limit):
    if limit > 1000 and sys.version_info < (3, 12):
        pytest.skip("the original crashes Python here too")
    fake = seeded()
    fake.add_provider(Loop)
    before = sys.getrecursionlimit()
    sys.setrecursionlimit(limit)
    try:
        with pytest.raises(RecursionError):
            fake.loop()
    finally:
        sys.setrecursionlimit(before)


def test_token_that_names_itself_in_a_thread():
    fake = seeded()
    fake.add_provider(Loop)
    caught = []

    def run():
        try:
            fake.loop()
        except RecursionError as error:
            caught.append(error)

    thread = threading.Thread(target=run)
    thread.start()
    thread.join()
    assert caught


def test_provider_errors_pass_through():
    class Stops(BaseProvider):
        def stops(self):
            raise KeyboardInterrupt

    fake = seeded()
    fake.add_provider(Stops)
    with pytest.raises(KeyboardInterrupt):
        fake.parse("{{stops}}")


def test_provider_names_are_those_of_the_original():
    fake = seeded()
    assert fake.provider("faker.providers.lorem").__provider__ == "faker.providers.lorem"
    assert Faker(providers=["faker.providers.color"]).color_name()
    assert Faker(providers=["oxiport_faker.providers.color"]).color_name()
    assert Faker(includes=["faker.providers"]).name()


def test_dynamic_provider():
    fake = seeded()
    fake.add_provider(DynamicProvider("animal", ["cat", "dog"]))
    assert fake.animal() in {"cat", "dog"}


@pytest.mark.parametrize("copied", [copy.deepcopy, lambda fake: pickle.loads(pickle.dumps(fake))])
def test_copies_give_the_same(copied):
    fake = seeded(["en_US", "de_DE"])
    fake.name()
    other = copied(fake)
    assert [other.name() for _ in range(5)] == [fake.name() for _ in range(5)]
    assert dir(other) == dir(fake)


@pytest.mark.parametrize(
    ("function", "value"),
    [
        (checksums.luhn_checksum, 7992739871),
        (checksums.calculate_luhn, "0012345"),
        (checksums.calculate_luhn, 2**70),
        (checksums.calculate_verhoeff, "142857"),
    ],
)
def test_check_digits(function, value):
    expected = {7992739871: 6, "0012345": 5, 2**70: 8, "142857": 0}[value]
    assert function(value) == expected


def test_distribution_with_weights():
    fake = seeded()
    result, expected = plainly(
        lambda: distribution.choices_distribution("abc", [1, 0.5, 2], fake.random, length=20), fake
    )
    assert result == expected


def test_listed_packages_are_those_of_pkgutil():
    providers = oxiport_faker.providers
    path = loading.get_path(providers)
    listed = loading.list_module(providers)
    assert listed == [name for _, name, is_package in __import__("pkgutil").iter_modules([path]) if is_package]


def test_no_warnings_on_ordinary_calls():
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        seeded().profile()


class Templates(BaseProvider):
    __use_weighting__ = True
    leaves = ("leaf",)
    marks = ("##",)
    patterns = ("{{leaf}}-{{number}}",)
    weightless = OrderedDict(a=0, b=0)

    def leaf(self):
        return self.random_element(self.leaves)

    def number(self):
        return self.numerify(self.random_element(self.marks))

    def nested(self):
        pattern = self.random_element(self.patterns)
        return self.generator.parse(pattern)

    def endless(self):
        return self.generator.parse(self.random_element(("{{endless}}",)))

    def looks_optional(self):
        if hasattr(self, "missing"):
            return self.random_element(self.marks)
        return self.leaf()

    def weightless_one(self):
        return self.random_element(self.weightless)


@pytest.fixture
def templates() -> Faker:
    fake = seeded()
    fake.add_provider(Templates)
    return fake


@pytest.mark.parametrize(
    "pattern", ["{{nested}}", "{{ leaf }}!", "{{looks_optional}}", "{{first_name_female}} {{city}}"]
)
def test_templates_in_rust(templates, pattern):
    assert rust.parse(templates.factories[0], pattern) is not NOT_MINE
    result, expected = plainly(lambda: templates.parse(pattern), templates)
    assert result == expected


def test_optional_attribute(templates):
    assert templates.parse("{{looks_optional}}") == "leaf"
    templates.factories[0].leaf.__self__.missing = True
    assert templates.parse("{{looks_optional}}") == "##"


@pytest.mark.parametrize("pattern", ["plain", "{{leaf:group}}", "{{{leaf}}}", "{{le af}}", "{{", "{{é}}", None])
def test_templates_left_to_python(templates, pattern):
    assert rust.parse(templates.factories[0], pattern) is NOT_MINE


def test_replaced_parts_of_templates(templates):
    with mock.patch.object(Templates, "random_element", lambda self, elements: "other"):
        assert templates.parse("{{leaf}}") == "other"
    with mock.patch.object(type(templates.factories[0]), "format", lambda self, name: name.upper()):
        assert templates.parse("{{leaf}}") == "LEAF"
    templates.factories[0].leaf = lambda: 5
    assert templates.parse("{{leaf}}") == "5"


def test_errors_in_templates(templates):
    with pytest.raises(AttributeError, match="Unknown formatter 'nope' with locale 'en_US'"):
        templates.parse("{{leaf}} {{nope}}")
    with pytest.raises(ValueError, match="Total of weights must be greater than zero"):
        templates.parse("{{weightless_one}}")
    with pytest.raises(RecursionError):
        templates.parse("{{endless}}")
    assert templates.parse("{{leaf}}") == "leaf"


@pytest.mark.parametrize("text", ["  A  b--c_d.é ", "", "-", "A\x1cB\tC", "Ünï ☃ x", "a.b.c", "K'Ü"])
def test_slugs(text):
    for options in ({}, {"allow_dots": True}, {"allow_unicode": True}):
        result = slugs.slugify(text, **options)
        with mock.patch.object(slugs, "_rust", _plain.Engine(NOT_MINE)):
            assert slugs.slugify(text, **options) == result


class Computed(Templates):
    """Providers whose attributes run code when they are read."""

    def __init__(self, generator):
        super().__init__(generator)
        self.reads = 0

    @property
    def leaves(self):
        self.reads += 1
        self.generator.random = random.Random(99)
        return tuple(range(1000))

    def swap(self):
        self.random_digit = lambda: "D"
        return "h"

    def swapped(self):
        return self.numerify(self.generator.parse(self.random_element(("{{swap}} {{nested}} ##",))))


def test_computed_attributes_are_read_once():
    fake = seeded()
    fake.add_provider(Computed)
    provider = fake.factories[0].leaf.__self__
    provider.reads = 0
    assert fake.parse("{{leaf}}") == str(random.Random(99).choice(range(1000)))
    assert provider.reads == 1


def test_method_replaced_during_a_template():
    fake = seeded()
    fake.add_provider(Computed)
    assert fake.parse("{{swapped}}").endswith(" DD")


def test_missing_token_asks_once():
    asked = []

    class Asking(oxiport_faker.Generator):
        def __getattr__(self, name):
            asked.append(name)
            raise AttributeError(name)

    with pytest.raises(AttributeError, match="Unknown formatter 'nothere'"):
        Asking().parse("{{nothere}}")
    assert asked.count("nothere") == 1


def test_own_hasattr_is_used(templates):
    class Own(BaseProvider):
        values = ("value",)

    namespace = {"hasattr": lambda *_: False}
    exec(
        "def optional(self):\n"
        "    if hasattr(self, 'values'):\n"
        "        return self.random_element(self.values)\n"
        "    return self.other()\n",
        namespace,
    )
    Own.optional = namespace["optional"]
    Own.other = lambda self: "other"
    templates.add_provider(Own)
    assert templates.parse("{{optional}}") == "other"


def test_token_text_is_joined(templates):
    class Text(str):
        def __iter__(self):
            return iter("ITER")

    class Value:
        def __str__(self):
            return Text("plain")

    templates.factories[0].value = Value
    assert templates.parse("a{{value}}b") == "aITERb"


def test_words_that_change_the_list():
    words = []

    class Word(str):
        def title(self):
            del words[2:]
            return self.upper()

    words.extend(Word(f"w{number}") for number in range(50))
    drawn = seeded().sentences(3, ext_word_list=words)
    assert set(" ".join(drawn[1:]).lower().replace(".", "").split()) <= {"w0", "w1"}


def test_word_list_from_getattr():
    class Lazy(Lorem):
        reads = 0

        def __getattr__(self, name):
            if name != "word_list":
                raise AttributeError(name)
            Lazy.reads += 1
            return [f"w{Lazy.reads}"]

    provider = Lazy(oxiport_faker.Generator())
    assert [sentence[:2] for sentence in provider.sentences(3)] == ["W1", "W2", "W3"]


def test_other_threads_run_during_long_calls():
    ticks = []
    done = threading.Event()

    def tick():
        while not done.wait(0.001):
            ticks.append(time.perf_counter())

    def ran_meanwhile():
        start = time.perf_counter()
        fake.text(900_000)
        end = time.perf_counter()
        margin = (end - start) / 4
        return any(start + margin < moment < end - margin for moment in ticks)

    fake = seeded()
    thread = threading.Thread(target=tick)
    thread.start()
    try:
        assert any(ran_meanwhile() for _ in range(20))
    finally:
        done.set()
        thread.join()


def test_fixture_is_the_port(faker):
    assert isinstance(faker, oxiport_faker.Faker)
