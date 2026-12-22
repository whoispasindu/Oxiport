import copy
import pickle
import subprocess
import sys
from importlib.metadata import version
from pathlib import Path

import pytest

import oxiport_pyphen as port
from oxiport_pyphen import DataInt, HyphDict, Pyphen


def write(tmp_path, *patterns, encoding="UTF-8"):
    path = tmp_path / "hyph_test.dic"
    path.write_bytes("\n".join([encoding, *patterns]).encode(encoding))
    return path


def uses_rust(hyphenation):
    return hyphenation._find_engine() is not None


def describe(points):
    return [(int(point), point.data) for point in points]


def test_version():
    assert port.__version__ == port.VERSION == "0.19.0"
    assert port.__oxiport_version__ == version("oxiport-pyphen")


def test_works_without_the_original():
    code = (
        "import sys; sys.modules['pyphen'] = None; import oxiport_pyphen as p;"
        "print(sum(isinstance(p.Pyphen(lang=lang).inserted('abcdefgh'), str) for lang in p.LANGUAGES))"
    )
    command = [sys.executable, "-c", code]
    output = subprocess.run(command, capture_output=True, text=True, check=True).stdout
    assert int(output) == len(port.LANGUAGES)


@pytest.mark.parametrize("path", sorted(set(port.LANGUAGES.values())), ids=lambda path: path.stem)
def test_rust_reads_every_dictionary(path):
    assert uses_rust(HyphDict(path))


def test_unknown_name():
    with pytest.raises(AttributeError, match="has no attribute 'missing'"):
        _ = port.missing


def test_names_loaded_on_first_use():
    assert port.parse("a1b") == [("", "a"), ("1", "b"), ("", "")]
    assert port.parse_hex("x", "^^41") == "x"
    assert {"re", "resources", "parse", "parse_hex"} <= set(dir(port))
    assert port.re.compile("a")
    assert port.resources.files


def test_positions_are_cached():
    hyphenation = HyphDict(port.LANGUAGES["en_US"])
    assert hyphenation.positions("Hyphenation") is hyphenation.positions("hyphenation")
    assert list(hyphenation.cache) == ["hyphenation"]


def test_points_are_data_ints():
    points = HyphDict(port.LANGUAGES["hu"]).positions("kulissza")
    assert {type(point) for point in points} == {DataInt}
    assert [vars(point) for point in points if point == 2] == [{"data": None}]
    assert [point.data for point in points if point == 5] == [("sz=", -1, 1)]


def test_patterns_can_be_changed(tmp_path):
    hyphenation = HyphDict(write(tmp_path, "a1b", "a1bc/x=y,1,2"))
    assert hyphenation.patterns == {"ab": (1, (1,)), "abc": (1, (1,))}
    assert hyphenation.patterns["abc"][1][0].data == ("x=y", -1, 2)
    hyphenation.patterns["cd"] = 1, (1,)
    assert describe(hyphenation.positions("abcd")) == [(1, ("x=y", -1, 2)), (3, None)]


def test_patterns_can_be_replaced(tmp_path):
    hyphenation = HyphDict(write(tmp_path, "a1b"))
    hyphenation.patterns = {"bc": (1, (1,))}
    assert describe(hyphenation.positions("abc")) == [(2, None)]


def test_maxlen_is_used(tmp_path):
    hyphenation = HyphDict(write(tmp_path, "a1b", "a2bc"))
    assert hyphenation.maxlen == 3
    assert hyphenation.positions("abc") == []
    hyphenation.maxlen = 2
    hyphenation.cache.clear()
    assert hyphenation.positions("abc") == [1]


@pytest.mark.parametrize("clone", [copy.copy, copy.deepcopy, lambda value: pickle.loads(pickle.dumps(value))])
def test_copies(tmp_path, clone):
    original = Pyphen(filename=write(tmp_path, "a1b", "c1d/x=y,1,2"), left=1, right=1, cache=False)
    for _ in range(2):
        assert clone(original).inserted("abcd") == original.inserted("abcd") == "a-bx-y"
        assert describe(clone(original.hd).positions("abcd")) == describe(original.hd.positions("abcd"))
    assert uses_rust(original.hd) == (clone is not copy.copy)


def test_subclass_with_its_own_positions():
    class Fixed(HyphDict):
        def positions(self, word):
            return [point for point in super().positions(word) if point != 2]

    hyphenator = Pyphen(lang="en_US")
    hyphenator.hd = Fixed(port.LANGUAGES["en_US"])
    assert hyphenator.inserted("hyphenation") == "hyphen-ation"


@pytest.mark.parametrize("word", ["hyphenation\ud800", "\ud800", b"hyphenation", "hyphenation" * 200])
def test_unusual_words_keep_using_rust(word):
    hyphenation = HyphDict(port.LANGUAGES["en_US"])
    slow = HyphDict(port.LANGUAGES["en_US"])
    assert slow.patterns
    assert not uses_rust(slow)
    assert hyphenation.positions(word) == slow.positions(word)
    assert uses_rust(hyphenation)


def test_colliding_patterns_load_quickly(tmp_path):
    hyphenation = HyphDict(write(tmp_path, *("1" + "^^00" * length for length in range(1, 400))))
    assert not uses_rust(hyphenation)
    assert hyphenation.positions("a\0b") == [1]


@pytest.mark.parametrize(
    ("patterns", "error"),
    [
        ([], ValueError),
        (["% only a comment"], ValueError),
        (["a1b/x=y"], IndexError),
        (["a1b/x=y,one,2"], ValueError),
    ],
)
def test_broken_files(tmp_path, patterns, error):
    with pytest.raises(error):
        HyphDict(write(tmp_path, *patterns))


def test_unknown_encoding(tmp_path):
    path = tmp_path / "hyph_test.dic"
    path.write_text("no-such-encoding\na1b")
    with pytest.raises(LookupError):
        HyphDict(path)


def test_missing_file():
    with pytest.raises(FileNotFoundError):
        Pyphen(filename=Path("missing.dic"))


def test_patterns_rust_does_not_read(tmp_path):
    hyphenation = HyphDict(write(tmp_path, "a\N{ARABIC-INDIC DIGIT THREE}b"))
    assert not uses_rust(hyphenation)
    assert hyphenation.positions("ab") == [1]
