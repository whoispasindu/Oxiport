"""The rules of the port: the same results as the original, also after changes."""

from __future__ import annotations

import copy
import re
import sys
import threading
from types import ModuleType
from typing import Any

import pytest

import oxiport_linkify_it as port
from oxiport_linkify_it import _fast, main, ucre

METHODS = ("pretest", "test", "match", "match_at_start")


def shown(value: Any) -> Any:
    if isinstance(value, list):
        return [shown(each) for each in value]
    if type(value).__name__ == "Match":
        return list(vars(value).items()), value.raw is value.text, value.url is value.text
    return type(value).__name__, value


def outcome(linkify: Any, method: str, *arguments: Any) -> Any:
    try:
        return shown(getattr(linkify, method)(*arguments))
    except Exception as error:
        return "error", type(error).__name__, str(error).replace("oxiport_linkify_it", "linkify_it").split(" at 0x")[0]


def patterns(linkify: Any) -> list[tuple[str, Any]]:
    return [
        (name, (value.pattern, value.flags) if isinstance(value, re.Pattern) else value)
        for name, value in linkify.re.items()
    ]


def same(one: Any, other: Any, *texts: Any) -> None:
    for text in texts:
        for method in METHODS:
            assert outcome(one, method, text) == outcome(other, method, text), (method, ascii(text)[:200])
    assert list(vars(one)) == list(vars(other))
    assert patterns(one) == patterns(other)


@pytest.fixture
def pair(original: ModuleType):
    def build(*arguments: Any, **options: Any) -> tuple[Any, Any]:
        return original.LinkifyIt(*arguments, **options), port.LinkifyIt(*arguments, **options)

    return build


TEXTS = [
    "",
    "nolink",
    'see http://a.com/x(y)[z]{w}\'s "q"... and b@c.de, //d.org/?q=1! www.e.net.',
    "HTTP://LOCALHOSt:8080/a,,b;;c--d---e FTP://u:p@1.2.3.4:65535 mailto:Me@X.COM",
    "http://a.com:65536 http://a.com:123456 x.com:99999 256.1.1.1 1.1.1.1:80",
    "httpſ://a.com maİlto:a@b.com maılto:a@b.com //localhoſt/ РФ.рф a.РФ xn--p1ai.xn--P1AI",
    ">a.com <b.org ｜c.net $d.com a$e.com _f.com .g.com /h.com -i.com @j.com",
    "a.com\ud800 http://b.com/\udfff 😀.com \x00a.de\x00",
    "text@example.com---foo http://e.com/foo---bar a---.com http://a---.b",
    "http://a.com/" + "(" + "a" * 1000 + ")",
    "http://a.com/" + "(" + "a" * 1001 + ")",
    "http://a.com/" + '"' + "a" * 100 + '"' + " '" + "a" * 101 + "'",
    "http://a.com/" + "b" * 20_000,
    "mailto:" * 50,
    "a." * 10 + "com " + "a." * 11 + "com",
    "a" * 63 + ".com " + "a" * 64 + ".com",
]


@pytest.mark.parametrize(
    "options",
    [
        {},
        {"fuzzy_ip": True},
        {"---": True},
        {"fuzzy_link": False},
        {"fuzzy_email": False},
        {"fuzzy_link": None, "fuzzy_email": 0},
        {"fuzzy_ip": "yes"},
    ],
)
def test_same_results(pair, options):
    same(*pair(options=options), *TEXTS)


@pytest.mark.parametrize(
    "tlds",
    [["s"], ["a", "a]"], ["co", "uk", "co.uk"], ["a|b"], [""], ["δοκιμή"], ["рус", "онлайн", "中国"], "myroot", []],
)
def test_tlds(pair, tlds):
    text = "x.s y.a ..a] z.co.uk q.a q.b r.δοκιμή ДОМ.РУС a.онлайн ex.中国 m.myroot n.xn--p1ai o.de"
    for keep in (False, True):
        one, other = pair()
        one.tlds(tlds, keep)
        other.tlds(tlds, keep)
        same(one, other, text, "ı..a]", "a.ſ a.S")


def validate(self, text, position):
    found = re.match(r"\w+", text[position:])
    return len(found.group()) if found else 0


def normalize(self, match):
    match.url = "seen:" + match.url


@pytest.mark.parametrize(
    "name, rule",
    [
        ("skype:", "http:"),
        ("@", "//"),
        ("a.b|c:", "mailto:"),
        ("KK:", "https:"),
        ("é:", "http:"),
        ("skype:", "nothing:"),
        ("http:", None),
        ("//", None),
        ("mailto:", None),
        ("git:", {"validate": r"^\w+"}),
        ("git:", {"validate": re.compile(r"^\w+")}),
        ("git:", {"validate": validate}),
        ("git:", {"validate": r"^\w+", "normalize": normalize}),
    ],
)
def test_schemas(pair, name, rule):
    one, other = pair()
    one.add(name, rule)
    other.add(name, rule)
    text = f"a {name}//b.com {name}x@y.de {name.upper()}//c.org git:abc http://d.com {name}def"
    same(one, other, text, f"{name}//b.com")


def test_all_schemas_disabled(pair):
    one, other = pair()
    for name in ("http:", "https:", "ftp:", "//", "mailto:"):
        one.add(name, None)
        other.add(name, None)
    same(one, other, "a http://b.com c@d.com", " x", "x")


@pytest.mark.parametrize("key", ["pretest", "schema_test", "schema_search", "schema_at_start", "link_no_ip_fuzzy"])
def test_changed_patterns(pair, key):
    one, other = pair()
    same(one, other, "x http://a.com b.com")
    one.re[key] = other.re[key] = "(^|x)(http:)"
    same(one, other, "x http://a.com b.com", "http://a.com", "xhttp://a.com")


@pytest.mark.parametrize("key", ["http", "not_http", "mailto"])
def test_changed_compiled_patterns(pair, key):
    one, other = pair()
    one.re[key] = other.re[key] = re.compile("//a")
    same(one, other, "http://a.com //a.com mailto:a@b.com")


def test_patterns_compiled_later_from_changed_sources(pair):
    one, other = pair()
    for linkify in (one, other):
        linkify.re["src_path"] = "x*"
        linkify.re["src_email_name"] = "y+"
    same(one, other, "mailto:yy@b.com http://a.comxx/", "//a.comxx")


def test_patterns_compiled_later_keep_their_order(pair):
    one, other = pair()
    same(one, other, "mailto:a@b.com //c.com http://d.com")
    assert list(one.re)[-3:] == list(other.re)[-3:] == ["mailto", "not_http", "http"]


def test_long_dash_option_set_after_compiling(pair):
    one, other = pair()
    same(one, other, "a.com---b")
    one.set({"---": True})
    other.set({"---": True})
    same(one, other, "a.com---b http://c.com/d---e")


def test_replaced_methods_and_classes(pair, monkeypatch, original):
    one, other = pair()
    text = "http://a.com b@c.com d.com"
    for module in (original, port):
        monkeypatch.setattr(module.main.LinkifyIt, "normalize", lambda self, match: setattr(match, "url", "n"))
    same(one, other, text)
    monkeypatch.undo()

    def init(self, text, schema, index, last_index):
        self.url = self.schema = schema
        self.index, self.last_index = index, last_index

    for module in (original, port):
        monkeypatch.setattr(module.main.Match, "__init__", init)
    assert [vars(found) for found in one.match(text)] == [vars(found) for found in other.match(text)]
    monkeypatch.undo()

    for module in (original, port):
        monkeypatch.setattr(module.main, "MAX_LENGTH", 3)
    same(one, other, text)
    monkeypatch.undo()

    one.normalize = other.normalize = lambda match: setattr(match, "url", "own")
    same(one, other, text)
    del one.normalize, other.normalize
    one.test_schema_at = other.test_schema_at = lambda *arguments: 2
    same(one, other, text)


@pytest.mark.parametrize("name", ["len", "isinstance", "sorted"])
def test_hidden_built_in(pair, monkeypatch, original, name):
    one, other = pair()
    for module in (original, port):
        monkeypatch.setattr(module.main, name, lambda *arguments: 0, raising=False)
    same(one, other, "http://a.com b.com")


def test_the_rust_code_does_the_work(monkeypatch):
    seen = []
    library = _fast.library

    class Counting:
        def __getattr__(self, name):
            def call(*arguments):
                found = getattr(library, name)(*arguments)
                seen.append(found is not None)
                return found

            return call

    monkeypatch.setattr(_fast, "library", Counting())
    linkify = port.LinkifyIt()
    for method in METHODS:
        getattr(linkify, method)("http://a.com b@c.com d.com")
    linkify.add("skype:", "http:").match("skype://a.com")
    assert seen == [True] * 5


def test_subclasses_use_their_own_methods():
    class Own(port.LinkifyIt):
        def test_schema_at(self, text, name, position):
            return 3

    assert Own().match("http://a.com")[0].raw == "http://a"


def test_copies(pair):
    text = "http://a.com b@c.com d.com"
    one, other = pair()
    same(one, other, text)
    for make in (copy.copy, copy.deepcopy):
        same(make(one), make(other), text)


def test_patterns_are_built_once():
    one, other = port.LinkifyIt(), port.LinkifyIt()
    assert one.re is not other.re
    assert one.re["link_fuzzy"] is other.re["link_fuzzy"]
    assert one.re["schema_test"] is one.re["schema_search"]


def test_changed_ucre(monkeypatch):
    port.LinkifyIt()
    monkeypatch.setattr(ucre, "SRC_XN", "zz")
    assert port.LinkifyIt().re["src_xn"] == "zz"


@pytest.mark.parametrize("text", [None, b"a.com", 1, ["a.com"]])
def test_other_types(pair, text):
    one, other = pair()
    for method in METHODS:
        assert outcome(one, method, text) == outcome(other, method, text)


def test_string_subclass(pair):
    class Text(str):
        def __len__(self):
            return 0

    same(*pair(), Text("http://a.com"))


def test_match_at_start_of_a_long_text(pair):
    one, other = pair()
    for start in ("http://a.com", "nothing", "//a.com/" + "é" * 20_000, "mailto:é@"):
        same(one, other, start + " é" * 100_000)


def test_letters_of_other_scripts(pair, original):
    """Every letter that `classes::is_known` allows matches what `classes::fold` says."""
    letters = [chr(code) for code in (*range(0x400, 0x452), *range(0x5D0, 0x5EB), *range(0x621, 0x64B))]
    letters = [letter for letter in letters if letter == "Ё" or "А" <= letter <= "ё" or letter >= "א"]
    one, other = pair()
    one.tlds(letters)
    other.tlds(letters)
    cased = [chr(code) for code in range(0x110000) if chr(code).lower() != chr(code).upper()]
    for letter in [*letters, *cased]:
        assert one.pretest("a." + letter) == other.pretest("a." + letter), ascii(letter)


def test_threads():
    linkify = port.LinkifyIt()
    text = "see http://a.com/x and b@c.de or www.d.org " * 2000
    expected = shown(linkify.match(text))
    results = []
    threads = [threading.Thread(target=lambda: results.append(shown(linkify.match(text)))) for _ in range(4)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert results == [expected] * 4


def test_nothing_is_kept_for_an_object():
    linkify = port.LinkifyIt()
    before = sys.getrefcount(linkify)
    for method in METHODS:
        getattr(linkify, method)("http://a.com b@c.com d.com")
    assert sys.getrefcount(linkify) == before
    assert port.__name__ == main.__name__.rpartition(".")[0]


@pytest.mark.parametrize("end", ["", " ", "m", ".", "é", "-"])
def test_pretest_of_a_long_text(pair, end):
    """The start of a long text is read first: nothing there may count that the rest changes."""
    one, other = pair()
    for before in range(4085, 4100):
        text = "x" * (before - 4) + " a.co" + end + " y" * 50
        assert one.pretest(text) == other.pretest(text), before
        assert one.pretest("x" * before + text) == other.pretest("x" * before + text), before


def test_text_does_not_grow():
    text = "\u00e9 a.com " * 1000
    size = sys.getsizeof(text)
    assert len(port.LinkifyIt().match(text)) == 1000
    assert sys.getsizeof(text) == size


def test_list_that_python_has_to_read():
    linkify = port.LinkifyIt().tlds(["co.uk", "q\u00e9"])
    plain = port.LinkifyIt()
    for _ in range(3):
        assert [match.url for match in linkify.match("a.co.uk b.com")] == ["http://a.co.uk"]
        assert [match.url for match in plain.match("a.co.uk b.com")] == ["http://a.co.uk", "http://b.com"]
