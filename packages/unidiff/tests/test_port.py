"""Exercise the native paths and the original Python fallback."""

import copy
import pickle
from io import StringIO

import pytest

import oxiport_unidiff as port
from oxiport_unidiff import _fast, patch

DIFF = "--- a/file\tstamp source\n+++ b/file\tstamp target\n@@ -301,2 +401,2 @@ title\n old\n-before\n+after\n"
BINARY = "Binary file model has changed\n"


def test_versions_and_python_objects():
    assert port.VERSION == port.__version__.__version__ == "1.0.1"
    assert port.__oxiport_version__ == "0.1.0"
    parsed = port.PatchSet(DIFF)
    hunk = parsed[0][0]
    assert list(vars(hunk[0])) == ["source_line_no", "target_line_no", "diff_line_no", "line_type", "value"]
    assert hunk[0].line_type is patch.LINE_TYPE_CONTEXT
    assert hunk[0].source_line_no is hunk.source_start
    assert hunk[0].target_line_no is hunk.target_start
    assert patch.Line.__module__ == "oxiport_unidiff.patch"
    for copied in (copy.copy(parsed), copy.deepcopy(parsed), pickle.loads(pickle.dumps(parsed))):
        assert str(copied) == DIFF
        assert list(vars(copied[0])) == list(vars(parsed[0]))


@pytest.mark.parametrize("data", [DIFF, DIFF.encode(), DIFF.replace("old", "日本語"), BINARY, ""])
def test_text_native(data):
    parsed = port.PatchSet([])
    assert _fast.library.parse_text(parsed, data, None, False) is True
    assert str(parsed) == (data.decode() if isinstance(data, bytes) else data)


@pytest.mark.parametrize("metadata", [False, True])
def test_stream_native(metadata):
    parsed = port.PatchSet([])
    source = StringIO(DIFF)
    assert _fast.library.parse_lines(parsed, source, None, metadata) is True
    hunk = parsed[0][0]
    assert parsed.added == parsed.removed == 1
    assert len(hunk) == (0 if metadata else 3)
    assert source.read() == ""


@pytest.mark.parametrize("newline", ["\n", "", "\r", "\r\n", None])
@pytest.mark.parametrize("start", [0, 1, 500])
def test_string_io_like_the_original(original, newline, start):
    text = "x" + DIFF.replace("title\n", "title\r\n") + "Index: x\r===\n"
    results = []
    for module in (original, port):
        source = StringIO(text, newline=newline)
        source.seek(start)
        try:
            made = str(module.PatchSet(source))
        except module.UnidiffParseError as error:
            made = str(error)
        results.append((made, source.tell(), source.read()))
    assert results[0] == results[1]


def test_new_builtin_name_keeps_the_native_path(monkeypatch):
    monkeypatch.setattr("builtins._", 1, raising=False)
    parsed = port.PatchSet("")
    assert _fast.library.parse_text(parsed, DIFF, None, False) is True
    assert _fast.library.count(parsed, True) == 1


def test_fallback_preserves_input_position_and_partial_patch():
    source = iter(["--- a\n", "+++ b\n", "@@ -1 +1 @@\n", 3, "+unread\n"])
    parsed = port.PatchSet("")
    with pytest.raises(TypeError) as failure:
        parsed._parse(source, None, False)
    assert failure.value.__context__ is None
    assert len(parsed) == 1 and len(parsed[0]) == 0
    assert next(source) == "+unread\n"


def test_iterator_exception_and_observable_progress():
    class Input:
        def __init__(self):
            self.index = 0
            self.iterations = 0

        def __iter__(self):
            self.iterations += 1
            return self

        def __next__(self):
            self.index += 1
            if self.index <= 3:
                return lines[self.index - 1]
            assert len(parsed) == 1
            assert len(parsed[0]) == 0
            raise failure

    lines = DIFF.splitlines(keepends=True)
    failure = RuntimeError("from iterator")
    parsed = port.PatchSet("")
    data = Input()
    with pytest.raises(RuntimeError) as thrown:
        parsed._parse(data, None, False)
    assert thrown.value is failure
    assert data.iterations == 1
    assert data.index == 4


def test_individual_decoders_are_called_once():
    class Custom(bytes):
        def decode(self, encoding):
            calls.append(encoding)
            return super().decode(encoding)

    calls = []
    encoded = [Custom(line.encode()) for line in DIFF.splitlines(keepends=True)]
    assert str(port.PatchSet(encoded, encoding="utf-8")) == DIFF
    assert calls == ["utf-8"] * len(encoded)


def test_strings_and_modes_share_original_objects():
    binary = "".join(("Binary file ", "model has changed\n"))
    parsed = port.PatchSet([binary])
    assert parsed[0].source_file is parsed[0].target_file
    assert parsed[0].patch_info[0] is binary
    assert str(parsed[0]) is binary
    assert str(parsed) is binary
    parsed = port.PatchSet("diff --git a/a b/a\nindex 7..ac 100644\n")
    assert parsed[0].source_mode is parsed[0].target_mode


def test_metadata_and_annotations_do_not_disable_rust(monkeypatch):
    monkeypatch.setattr(patch.Line, "__annotations__", {"value": str}, raising=False)
    monkeypatch.setattr(patch.Line, "__doc__", "A line.")
    assert _fast.library.parse_text(port.PatchSet(""), DIFF, None, False) is True


@pytest.mark.parametrize("attr", ["Line", "RE_HUNK_HEADER", "LINE_TYPE_CONTEXT"])
def test_replaced_module_names_disable_parser(monkeypatch, attr):
    parsed = port.PatchSet("")
    monkeypatch.setattr(patch, attr, object())
    assert _fast.library.parse_text(parsed, DIFF, None, False) is None
    assert parsed == []


def test_replaced_class_and_instance_methods(monkeypatch):
    parsed = port.PatchSet(DIFF)
    hunk = parsed[0][0]
    monkeypatch.setattr(patch.Line, "is_added", property(lambda self: True))
    assert hunk.added == 3
    hunk.source_lines = lambda: iter(hunk[:1])
    assert hunk.source == [" old\n"]
    assert hunk.is_valid() is False
    monkeypatch.setattr(patch.Hunk, "append", lambda self, line: list.append(self, line.value))
    assert port.PatchSet(DIFF)[0][0] == ["old\n", "before\n", "after\n"]


def test_a_subclass_can_observe_its_methods():
    class Custom(port.PatchSet):
        def _parse(self, data, **kwargs):
            self.seen = next(data)

    assert Custom(DIFF).seen == "--- a/file\tstamp source\n"
    assert _fast.library.parse_text(Custom(DIFF), DIFF, None, False) is None


def test_huge_numbers_long_lines_and_deep_values():
    parsed = port.PatchSet("--- a\n+++ b\n@@ -1 +1 @@\n " + "枝" * 100_000 + "\n")
    assert len(parsed[0][0][0].value) == 100_001
    with pytest.raises((ValueError, port.UnidiffParseError)):
        port.PatchSet("--- a\n+++ b\n@@ -" + "9" * 6000 + ",1 +1 @@\n")
    deep = z = []
    for _ in range(1200):
        child = []
        z.append(child)
        z = child
    with pytest.raises(TypeError):
        port.PatchSet([deep])
    with pytest.raises(port.UnidiffParseError, match="Hunk is shorter"):
        port.PatchSet(DIFF.rsplit("+", 1)[0])


def test_instance_filter_and_non_string_binary_flag():
    parsed = port.PatchSet(DIFF)
    hunk = parsed[0][0]
    hunk.source_lines = lambda: iter(hunk[:1])
    assert hunk.source == [" old\n"]
    assert not hunk.is_valid()

    class Flag:
        def __bool__(self):
            raise ValueError("test binary flag")

    binary = port.PatchSet(BINARY)
    binary[0].is_binary_file = Flag()
    with pytest.raises(ValueError, match="test binary flag"):
        str(binary)


def test_fallback_from_list_keeps_the_new_iterator():
    parsed = port.PatchSet("")
    with pytest.raises(port.UnidiffParseError, match="Hunk is shorter"):
        parsed._parse(["--- a\n", "+++ b\n", "@@ -1 +1 @@\n", "-before\n"], None, False)
    assert len(parsed) == 1
    assert len(parsed[0]) == 0
