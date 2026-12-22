import copy
import pickle
import subprocess
import sys
from collections import UserString
from decimal import localcontext
from importlib.metadata import version

import num2words as original
import pytest
from num2words.base import Num2Word_Base as OriginalBase
from num2words.lang_EN import Num2Word_EN as OriginalEN

import oxiport_num2words as port
from oxiport_num2words._core import cardinal
from oxiport_num2words.base import Num2Word_Base
from oxiport_num2words.lang_EN import Num2Word_EN as PortEN
from oxiport_num2words.lang_IS import Num2Word_IS as PortIS
from oxiport_num2words.lang_RO import Num2Word_RO as PortRO

ENGLISH = [(OriginalEN, "original"), (PortEN, "port")]
RUST_LANGUAGES = [
    "ca", "da", "de", "en", "eo", "es", "fr", "fr_BE", "fr_CH", "is", "kn",
    "ko", "nl", "no", "pt", "pt_BR", "ro", "sl", "sv", "te", "tg",
]  # fmt: skip
SPELLED_LANGUAGES = [
    "am", "ar", "az", "be", "bn", "ce", "cs", "cy", "fa", "fi", "he", "hu", "id", "it",
    "ja", "kz", "lt", "lv", "pl", "ru", "sk", "sr", "tet", "th", "tr", "uk", "vi",
]  # fmt: skip
PYTHON_AROUND_RUST = {"write", "to_cardinal", "validate_number", "abs", "__setattr__", "<lambda>", "getcontext"}


def both(action):
    return [action(base) for base, _ in ENGLISH]


def run(code):
    command = [sys.executable, "-c", code]
    return subprocess.run(command, capture_output=True, text=True, check=True).stdout.split()


def test_versions():
    assert port.__oxiport_version__ == version("oxiport-num2words")
    assert port.__version__ == port.__upstream_version__ == version("num2words")


def test_every_public_name_is_available():
    public = {name for name in dir(original) if not name.startswith("_")} - {"unicode_literals"}
    assert public <= set(dir(port))
    for name in public:
        getattr(port, name)
    assert list(port.CONVERTER_CLASSES) == list(original.CONVERTER_CLASSES)
    assert port.CONVERTES_TYPES == original.CONVERTES_TYPES


def test_unknown_name():
    with pytest.raises(AttributeError, match="has no attribute 'missing'"):
        _ = port.missing


@pytest.mark.parametrize("lang", RUST_LANGUAGES)
def test_rust_writes_the_number(lang):
    theirs = OriginalBase.to_cardinal(original.CONVERTER_CLASSES[lang], 1234567)
    assert cardinal(port.CONVERTER_CLASSES[lang], 1234567) == theirs


@pytest.mark.parametrize("lang", SPELLED_LANGUAGES)
def test_no_python_code_spells_the_number(lang):
    converter = type(port.CONVERTER_CLASSES[lang])()
    converter.to_cardinal(1001)
    called = set()
    sys.setprofile(lambda frame, event, _: called.add(frame.f_code.co_name) if event == "call" else None)
    try:
        words = converter.to_cardinal(21000)
    finally:
        sys.setprofile(None)
    assert called <= PYTHON_AROUND_RUST
    assert words == original.num2words(21000, lang=lang)


def test_every_language_is_written_by_rust():
    tested = {type(port.CONVERTER_CLASSES[lang]) for lang in RUST_LANGUAGES + SPELLED_LANGUAGES}
    untested = {lang for lang, converter in port.CONVERTER_CLASSES.items() if type(converter) not in tested}
    assert untested == {"en_IN", "en_NG", "es_CO", "es_CR", "es_GT", "es_NI", "es_VE", "fr_DZ"}
    for lang in untested:
        assert cardinal(port.CONVERTER_CLASSES[lang], 1234567) is not NotImplemented


def attempt(function, *args, **kwargs):
    try:
        return function(*args, **kwargs)
    except Exception as error:
        return type(error), str(error)


def spelled(module, lang, change):
    converter = type(module.CONVERTER_CLASSES[lang])()
    converter.to_cardinal(1001)
    change(converter)
    return [attempt(converter.to_cardinal, number) for number in (0, 1, 21, 1002, 2_000_000)]


@pytest.mark.parametrize(
    ("lang", "change"),
    [
        ("ru", lambda c: setattr(c, "pluralize", lambda number, forms: "patched")),
        ("ru", lambda c: setattr(c, "_int2word", lambda number, *args, **kwargs: "patched")),
        ("hu", lambda c: setattr(c, "tens_to_cardinal", lambda number: "patched")),
        ("ja", lambda c: c.cards.__setitem__(20, "patched")),
        ("fi", lambda c: setattr(c, "is_title", True)),
        ("tet", lambda c: setattr(c, "count", 0)),
        ("tet", lambda c: setattr(c, "count", 7)),
        ("tet", lambda c: delattr(c, "count")),
        (
            "ar",
            lambda c: setattr(
                c, "extract_integer_and_decimal_parts", lambda: vars(c).update(integer_value=7, _decimalValue=0)
            ),
        ),
        ("az", lambda c: setattr(c, "DIGITS", {**c.DIGITS, 1: "patched", 2: "patched"})),
        ("fi", lambda c: c.cards.__setitem__(1, ("muu", 38))),
        ("he", lambda c: setattr(c, "MAXVAL", 1000)),
        ("hu", lambda c: setattr(c, "cards", type(port.CONVERTER_CLASSES["am"])().cards)),
        ("id", lambda c: setattr(c, "MAXVAL", 1000)),
        ("lt", lambda c: setattr(c, "parse_minus", lambda number: ("patched ", number))),
        ("lv", lambda c: setattr(c, "parse_minus", lambda number: ("patched ", number))),
        ("ru", lambda c: setattr(c, "_Num2Word_RU__chunk_cardianl", lambda *args, **kwargs: ["patched"])),
        ("tr", lambda c: setattr(c, "MAXVAL", 1000)),
    ],
)
def test_changed_converter_of_a_spelled_language(lang, change):
    assert spelled(port, lang, change) == spelled(original, lang, change)


@pytest.mark.parametrize(("lang", "name"), [("pl", "pluralize"), ("th", "split_six"), ("ja", "merge")])
def test_changed_class_of_a_spelled_language(monkeypatch, lang, name):
    def words(module):
        base = type(module.CONVERTER_CLASSES[lang])
        method = getattr(base, name)
        calls = []

        def patched(self, *args):
            calls.append(args)
            return method(self, *args)

        with monkeypatch.context() as patch:
            patch.setattr(base, name, patched)
            return base().to_cardinal(2_345), calls

    ours = words(port)
    assert ours == words(original)
    assert ours[1]


@pytest.mark.parametrize(
    "change",
    [
        lambda c: c.ords.__setitem__(1, ("muu", 38)),
        lambda c: setattr(c, "ords", {**c.ords, 1: ("muu", 38)}),
        lambda c: setattr(c, "verify_ordinal", lambda number: 1 / 0),
    ],
)
def test_changed_finnish_ordinals(change):
    def words(module):
        converter = type(module.CONVERTER_CLASSES["fi"])()
        change(converter)
        return [attempt(converter.to_ordinal, number) for number in (1, 21)]

    assert words(port) == words(original)


def test_removed_method_of_a_spelled_language(monkeypatch):
    base = type(port.CONVERTER_CLASSES["hu"])
    monkeypatch.delattr(base, "big_number_to_cardinal")
    assert base().to_cardinal(5) == "öt"


class Anything:
    def __eq__(self, other):
        raise RuntimeError


@pytest.mark.parametrize(
    ("lang", "args", "kwargs"),
    [
        ("uk", (False, 0.0), {}),
        ("uk", (1,), {}),
        ("ru", (), {"gender": UserString("f")}),
        ("sr", (), {"feminine": Anything()}),
        ("sr", (), {"feminine": 1}),
        ("lt", (), {"unknown": True}),
    ],
)
def test_unusual_arguments(lang, args, kwargs):
    def words(module):
        return attempt(module.CONVERTER_CLASSES[lang]._int2word, 1, *args, **kwargs)

    assert words(port) == words(original)


@pytest.mark.parametrize("number", [10_000_000.0, -12_300_000.0, 1e22])
def test_endless_hungarian_numbers_stop_at_once(number):
    calls = []
    sys.setprofile(lambda frame, event, _: calls.append(frame) if event == "call" else None)
    try:
        with pytest.raises(RecursionError):
            port.num2words(number, lang="hu")
    finally:
        sys.setprofile(None)
    assert len(calls) < 100
    with pytest.raises(RecursionError):
        original.num2words(number, lang="hu")


def test_persian_precision():
    def precisions(module):
        converter = type(module.CONVERTER_CLASSES["fa"])()
        seen = []
        for number in (0, 1.25, 0, 5):
            converter.to_cardinal(number)
            seen.append(getattr(converter, "precision", None))
        return seen

    assert precisions(port) == precisions(original)


def test_subclass_of_a_spelled_language():
    def words(module):
        class Plain(type(module.CONVERTER_CLASSES["cs"])):
            def pluralize(self, number, forms):
                return forms[0].upper()

        return Plain().to_cardinal(5_000)

    assert words(port) == words(original) == "pět TISÍC"


@pytest.mark.parametrize("lang", ["ar", "bn"])
@pytest.mark.parametrize("precision", [3, 28, 40])
def test_decimal_precision(lang, precision):
    def words(module):
        with localcontext() as context:
            context.prec = precision
            return [module.num2words(number, lang=lang) for number in (7, 12_345_678, 10**27 + 1, 10**30 + 1)]

    assert words(port) == words(original)


def test_every_language_works_without_the_original():
    code = (
        "import sys; sys.modules['num2words'] = None; import oxiport_num2words as n;"
        "print(sum(bool(n.num2words(21, lang=lang)) for lang in n.CONVERTER_CLASSES))"
    )
    assert run(code) == [str(len(port.CONVERTER_CLASSES))]


def test_import_loads_no_language():
    assert run("import sys, oxiport_num2words; print(*[m for m in sys.modules if '.lang_' in m])") == []


def test_first_use_loads_one_language():
    code = (
        "import sys, oxiport_num2words as n; n.num2words(5, lang='en');"
        "print(*sorted(m for m in sys.modules if '.lang_' in m))"
    )
    assert run(code) == ["oxiport_num2words.lang_EN", "oxiport_num2words.lang_EU"]


def test_replaced_converter_is_used(monkeypatch):
    class Loud(PortEN):
        def to_cardinal(self, value):
            return super().to_cardinal(value).upper()

    monkeypatch.setitem(port.CONVERTER_CLASSES, "en", Loud())
    monkeypatch.setitem(port.CONVERTER_CLASSES, "shout", Loud())
    assert port.num2words(21) == "TWENTY-ONE"
    assert port.num2words(21, lang="shout") == "TWENTY-ONE"


def test_subclass_with_its_own_merge():
    def words(base):
        class Plain(base):
            def merge(self, lpair, rpair):
                text, number = super().merge(lpair, rpair)
                return text.replace(" and ", " "), number

        return Plain().to_cardinal(1234), Plain().to_cardinal(1.5)

    theirs, ours = both(words)
    assert ours == theirs == ("one thousand, two hundred thirty-four", "one point five")


def test_subclass_with_its_own_words():
    def words(base):
        class Old(base):
            def setup(self):
                super().setup()
                self.negword = "negative "
                self.pointword = "dot"
                self.low_numwords = [*self.low_numwords[:-1], "nought"]

        return [Old().to_cardinal(value) for value in (0, -20, 10.05, 1000)]

    theirs, ours = both(words)
    assert ours == theirs == ["nought", "negative twenty", "ten dot nought five", "one thousand"]


@pytest.mark.parametrize("name", ["title", "splitnum", "clean", "merge", "float2tuple"])
def test_patched_class(monkeypatch, name):
    def words(base):
        converter = base()
        before = converter.to_cardinal(21.5)
        method = getattr(base, name)
        calls = []

        def patched(self, *args):
            calls.append(args)
            return method(self, *args)

        with monkeypatch.context() as patch:
            patch.setattr(base, name, patched)
            during = converter.to_cardinal(21.5)
        return before, during, calls, converter.to_cardinal(21.5)

    theirs, ours = both(words)
    assert ours == theirs
    assert ours[2]


@pytest.mark.parametrize("name", ["title", "splitnum", "clean", "merge", "float2tuple"])
def test_patched_object(name):
    def words(base):
        converter = base()
        converter.to_cardinal(21.5)
        method = getattr(converter, name)
        calls = []

        def patched(*args):
            calls.append(args)
            return method(*args)

        setattr(converter, name, patched)
        during = converter.to_cardinal(21.5)
        seen = list(calls)
        delattr(converter, name)
        return during, seen, converter.to_cardinal(21.5), len(calls) == len(seen)

    theirs, ours = both(words)
    assert ours == theirs
    assert ours[1]


@pytest.mark.parametrize(("base", "name"), [(PortIS, "pluralize"), (PortIS, "genderize"), (PortRO, "pluralize")])
def test_patched_helper(monkeypatch, base, name):
    converter = base()
    assert cardinal(converter, 2_000_000) is not NotImplemented
    monkeypatch.setattr(base, name, lambda self, *args: "patched")
    assert cardinal(converter, 2_000_000) is NotImplemented


@pytest.mark.parametrize(
    "change",
    [
        lambda c: c.cards.__setitem__(20, "score"),
        lambda c: c.cards.update({20: "score"}),
        lambda c: c.cards.pop(20),
        lambda c: c.cards.__delitem__(20),
        lambda c: c.cards.move_to_end(1),
        lambda c: setattr(c, "MAXVAL", 21),
        lambda c: setattr(c, "negword", "below zero"),
        lambda c: setattr(c, "pointword", "dot"),
        lambda c: setattr(c, "is_title", True),
        lambda c: setattr(c, "cards", type(c.cards)([(1, "I")])),
        lambda c: setattr(c, "cards", dict(c.cards)),
    ],
)
def test_changed_object(change):
    def words(base):
        converter = base()
        converter.to_cardinal(21)
        change(converter)
        results = []
        for value in (3, 20, 21, -5, 2.5):
            try:
                results.append(converter.to_cardinal(value))
            except Exception as error:
                results.append((type(error), str(error)))
        return results

    theirs, ours = both(words)
    assert ours == theirs


@pytest.mark.parametrize("duplicate", [copy.copy, copy.deepcopy, lambda c: pickle.loads(pickle.dumps(c))])
def test_copies(duplicate):
    converter = PortEN()
    converter.to_cardinal(21)
    twin = duplicate(converter)
    assert twin.cards == converter.cards
    assert twin.to_cardinal(1234) == converter.to_cardinal(1234)


def test_changing_a_deep_copy_keeps_the_first():
    converter = PortEN()
    converter.to_cardinal(21)
    twin = copy.deepcopy(converter)
    twin.cards[20] = "score"
    assert twin.to_cardinal(21) == "score-one"
    assert converter.to_cardinal(21) == "twenty-one"


def test_converter_without_cards():
    class Bare(Num2Word_Base):
        pass

    assert cardinal(Bare(), 5) is NotImplemented
    assert cardinal(object(), 5) is NotImplemented


@pytest.mark.parametrize("number", [2**127, 2**128, 10**40, -(10**40), 10**305, 10**306, 10**400])
@pytest.mark.parametrize("lang", ["en", "fr", "de"])
def test_huge_numbers(lang, number):
    def words(module):
        try:
            return module.num2words(number, lang=lang)
        except OverflowError as error:
            return str(error)

    assert words(port) == words(original)
