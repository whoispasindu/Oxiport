"""What the original tests do not cover: files, options, changes by the program, and long or deep input."""

from __future__ import annotations

import io
import json
import subprocess
import sys
import threading

import pytest

import oxiport_json_repair as library
from oxiport_json_repair import _live
from oxiport_json_repair.json_parser import JSONParser
from oxiport_json_repair.parse_string_helpers.parse_boolean_or_null import LITERAL_VALUES
from oxiport_json_repair.utils import constants

BROKEN = "{name: 'Ann', \"tags\": [red, 'green',], age: 31"
FIXED = {"name": "Ann", "tags": ["red", "green"], "age": 31}


@pytest.fixture
def answers(monkeypatch):
    """The answers of the Rust code while a test runs."""
    found = []
    rust = _live._rust

    class Spy:
        def __getattr__(self, name):
            return getattr(rust, name)

        def repair(self, *arguments):
            found.append(rust.repair(*arguments))
            return found[-1]

    monkeypatch.setitem(vars(_live), "_rust", Spy())
    return found


def used_rust(answers):
    return bool(answers) and all(answer is not NotImplemented for answer in answers)


def test_ordinary_calls_use_rust(answers):
    assert library.loads(BROKEN) == FIXED
    assert library.repair_json(BROKEN) == json.dumps(FIXED)
    assert library.repair_json(BROKEN, indent=2, ensure_ascii=False) == json.dumps(FIXED, indent=2)
    assert library.repair_json(BROKEN, separators=(",", ":")) == json.dumps(FIXED, separators=(",", ":"))
    assert library.repair_json(BROKEN, logging=True)[0] == FIXED
    assert library.load(io.StringIO(BROKEN)) == FIXED
    assert library.loads(json.dumps(FIXED)) == FIXED
    assert len(answers) == 7
    assert used_rust(answers)


@pytest.mark.parametrize(
    "value",
    [
        1e16,
        1e15,
        1e-5,
        0.0001,
        1.5e300,
        5e-324,
        -0.0,
        0.1,
        123456789.125,
        1e22,
        2**-25,
        80000000000000.125,
        1200000000000000.25,
    ],
)
def test_floats_are_written_like_python(value):
    text = json.dumps([value, 2])
    assert library.repair_json(f"[{value!r}, 2") == text
    assert library.repair_json(text) == text


def test_special_numbers():
    assert library.repair_json("[NaN, Infinity, -Infinity, 1e999]") == "[NaN, Infinity, -Infinity, Infinity]"
    assert library.loads(f"[{'9' * 30}, 007") == [int("9" * 30), 7]
    assert library.loads("[" + "1" * 4000) == [int("1" * 4000)]


@pytest.mark.parametrize("number", ["1" * 700, "[" * 120 + "]" * 120])
def test_long_and_deep_values_after_member_lines(number):
    text = f"{{name: Ann,\nage: {number}}}"
    lines = f"{{name: Ann,\ncity: Rome,\ntags: [{number}],\nage: 3}}"
    assert library.loads(text) == {"name": "Ann", "age": json.loads(number)}
    assert library.loads(lines) == {"name": "Ann", "city": "Rome", "tags": [json.loads(number)], "age": 3}


def test_surrogates():
    assert library.repair_json('["\\ud83d\\ude00", "\\ud83d"]') == '["\\ud83d\\ude00", "\\ud83d"]'
    assert library.loads('["\\ud83d",]') == ["\ud83d"]
    assert library.loads('{"a": "\ud83d",}') == {"a": "\ud83d"}


def test_files(tmp_path):
    path = tmp_path / "broken.json"
    path.write_text(BROKEN, encoding="ascii")
    assert library.from_file(str(path)) == FIXED
    path.write_text("é " + BROKEN, encoding="utf-8")
    with path.open(encoding="utf-8") as file:
        file.read(2)
        assert library.load(file) == FIXED
        assert file.read() == ""
    with path.open(encoding="ascii") as file, pytest.raises(UnicodeDecodeError):
        library.load(file)


def test_a_file_class_of_the_program(answers):
    class File(io.StringIO):
        def read(self, *size):
            return super().read(*size).replace("Ann", "Bob")

    assert library.load(File(BROKEN))["name"] == "Bob"
    assert not answers


def test_replaced_functions_are_used(monkeypatch):
    with monkeypatch.context() as patch:
        patch.setattr(JSONParser, "parse_number", lambda self: setattr(self, "index", self.index + 2) or "patched")
        assert library.loads(BROKEN)["age"] == "patched"
    with monkeypatch.context() as patch:
        patch.setattr(constants, "STRING_DELIMITERS", ["'"])
        assert not _live._rust.is_ready()
    with monkeypatch.context() as patch:
        patch.setitem(LITERAL_VALUES, "nan", None)
        assert library.loads("{a: nan, b: 1}") == {"a": None, "b": 1}
    with monkeypatch.context() as patch:
        patch.setattr(json, "_default_decoder", json.JSONDecoder(parse_float=str))
        assert library.loads("[1.5]") == ["1.5"]
    with monkeypatch.context() as patch:
        patch.setattr(json, "loads", lambda text: "patched")
        assert library.loads("[1]") == "patched"
    with monkeypatch.context() as patch:
        patch.setattr(json, "dumps", lambda *_, **__: "patched")
        assert library.repair_json(BROKEN) == "patched"
    assert _live._rust.is_ready()
    assert library.loads(BROKEN) == FIXED


@pytest.mark.parametrize("depth", [50, 100, 330, 5000])
def test_deep_input(depth):
    text = "[" * depth + "1"
    _live._rust.pause(True)
    try:
        expected = library.loads(text, skip_json_loads=True)
    except ValueError:
        _live._rust.pause(False)
        with pytest.raises(ValueError, match="nesting exceeds"):
            library.loads(text, skip_json_loads=True)
    else:
        _live._rust.pause(False)
        assert library.loads(text, skip_json_loads=True) == expected


def test_threads():
    text = json.dumps([FIXED] * 300)[:-2]
    results = []
    threads = [threading.Thread(target=lambda: results.append(library.loads(text))) for _ in range(8)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert results == [[FIXED] * 300] * 8


@pytest.mark.parametrize("text", ['"[" + "{a: \'some text\', b: [1, 2, x]}, " * 600000', "'{]' * 60000"])
def test_ctrl_c_stops_long_work(text):
    code = f"""
import _thread, threading, time
import oxiport_json_repair
text = {text}
threading.Timer(0.3, _thread.interrupt_main).start()
start = time.monotonic()
try:
    oxiport_json_repair.loads(text, skip_json_loads=True)
except KeyboardInterrupt:
    print("stopped", time.monotonic() - start < 3)
"""
    result = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, check=False)
    assert result.stdout.strip() == "stopped True", result.stderr


def test_errors_of_the_program_are_raised_once():
    class Encoder(json.JSONEncoder):
        calls = 0

        def encode(self, value):
            Encoder.calls += 1
            raise UnicodeError("mine")

    with pytest.raises(UnicodeError, match="mine"):
        library.repair_json(json_fd=io.StringIO("[1, 2"), cls=Encoder)
    assert Encoder.calls == 1
