"""What the port does itself: its Rust table, changed libraries, and loading other libraries later."""

from __future__ import annotations

import copy
import doctest
import inspect
import pickle
import subprocess
import sys
import typing
import urllib.parse
from pathlib import Path
from unittest import mock

import idna
import pytest
import requests

import oxiport_tldextract as tldextract
from oxiport_tldextract import _live, cache, remote, suffix_list
from oxiport_tldextract import tldextract as module

RULES = "com\nuk\nco.uk\n*.ck\n!www.ck\nрф\n食狮.公司\n// ===BEGIN PRIVATE DOMAINS===\nblogspot.com\n*.app.com\n"


@pytest.fixture
def tool(tmp_path: Path) -> tldextract.TLDExtract:
    rules = tmp_path / "rules.dat"
    rules.write_text(RULES, encoding="utf-8")
    found = tldextract.TLDExtract(cache_dir=None, suffix_list_urls=[rules.as_uri()])
    found("com")
    return found


def is_done_by_rust(tool: tldextract.TLDExtract, url: str, with_private: bool | None = None) -> bool:
    return _live.rust.extract(tool, url, with_private) is not None


@pytest.mark.parametrize(
    ("url", "expected"),
    [
        ("http://A.B.Co.Uk:80/x@y", ("A", "B", "Co.Uk")),
        ("u@v:p@a.com?b//c", ("", "a", "com")),
        ("a+b://a.com", ("", "a", "com")),
        ("a_b://a.com", ("", "a_b", "")),
        ("\x1fa.com.\u3002", ("", "a", "com")),
        ("a\uff61com", ("", "a", "com")),
        ("x.www.ck", ("x", "www", "ck")),
        ("x.y.ck", ("", "x", "y.ck")),
        ("ck", ("", "ck", "")),
        ("a.РФ", ("", "a", "РФ")),
        ("a.XN--P1ai", ("", "a", "XN--P1ai")),
        ("a.xn--p1a", ("a", "xn--p1a", "")),
        ("xn--85x722f.xn--55qx5d", ("", "", "xn--85x722f.xn--55qx5d")),
        ("1.2.3.4", ("", "1.2.3.4", "")),
        ("1.2.3.04", ("1.2.3", "04", "")),
        ("1.2.3.256", ("1.2.3", "256", "")),
        ("[::1]:80", ("", "[::1]", "")),
        ("[1.x", ("[1", "x", "")),
        ("", ("", "", "")),
    ],
    ids=ascii,
)
def test_rust_results(tool: tldextract.TLDExtract, url: str, expected: tuple[str, str, str]):
    assert is_done_by_rust(tool, url)
    found = tool(url)
    assert (found.subdomain, found.domain, found.suffix) == expected
    with mock.patch.object(module, "lenient_netloc", lambda url: remote.lenient_netloc(url)):
        assert not is_done_by_rust(tool, url)
        assert tool(url) == found


@pytest.mark.parametrize("url", ["a.\ud800.com", "[::1.2.3.4]", "[x]", "xn--é.com", "xn--a-.com"], ids=ascii)
def test_rare_hosts_are_left_to_python(tool: tldextract.TLDExtract, url: str):
    assert not is_done_by_rust(tool, url)
    assert tool(url).domain in ("a", "\ud800", "[::1.2.3.4]", "[x]", "xn--é", "xn--a-")
    assert is_done_by_rust(tool, "a.com")


def test_private_suffixes(tool: tldextract.TLDExtract):
    for url in ["a.b.blogspot.com", "a.b.c.app.com"]:
        assert is_done_by_rust(tool, url, True)
        found = tool(url, include_psl_private_domains=True)
        assert (found.is_private, found.registry_suffix, found.domain) == (True, "com", "b")
        assert tool(url).suffix == tool(url).registry_suffix == "com"
    tool._extractor.include_psl_private_domains = True
    assert tool("b.blogspot.com").is_private


def test_ascii_names_in_the_list():
    tool = tldextract.TLDExtract(cache_dir=None, suffix_list_urls=(), extra_suffixes=["xn--a", "b.xn--p1ai", "xn--b"])
    assert [tool(url).suffix for url in ["a.xn--a", "a.b.рф", "a.b.xn--p1ai", "a.xn--b"]] == [
        "xn--a",
        "рф",
        "xn--p1ai",
        "xn--b",
    ]


@pytest.mark.parametrize("name", ["__call__", "extract_str", "_extract_netloc", "_get_tld_extractor"])
def test_changed_methods(tool: tldextract.TLDExtract, name: str):
    with (
        mock.patch.object(tldextract.TLDExtract, name, side_effect=ZeroDivisionError),
        pytest.raises(ZeroDivisionError),
    ):
        tool("a.com")
    if name != "__call__":
        with mock.patch.object(tool, name, side_effect=ZeroDivisionError), pytest.raises(ZeroDivisionError):
            tool("a.com")
    tool.note = "a field of the program"
    assert is_done_by_rust(tool, "a.com")


def test_changed_parts(tool: tldextract.TLDExtract):
    with mock.patch.object(module, "ExtractResult", lambda *parts, **more: more["domain"]):
        assert tool("a.com") == "a"
    with mock.patch.object(type(tool._extractor), "suffix_index", return_value=None):
        assert tool("a.com").suffix == ""
    with mock.patch("idna.decode", side_effect=UnicodeError), mock.patch.object(module, "idna"):
        assert not is_done_by_rust(tool, "a.xn--p1ai")
    assert is_done_by_rust(tool, "a.xn--p1ai")
    with mock.patch.object(module, "TLD_EXTRACTOR", tool):
        assert tldextract.extract("a.b.ck").suffix == "b.ck"
        assert is_done_by_rust(module.TLD_EXTRACTOR, "a.com")


def test_changed_trie(tool: tldextract.TLDExtract):
    tool._extractor.tlds_excl_private_trie.add_suffix("new")
    assert tool("a.new").suffix == "new"
    assert tool("a.blogspot.com", include_psl_private_domains=True).suffix == "blogspot.com"
    with pytest.raises(AttributeError, match="no attribute 'other'"):
        tool._extractor.other()


def test_subclass(tool: tldextract.TLDExtract):
    class Tool(tldextract.TLDExtract):
        def extract_str(self, url, include_psl_private_domains=None, session=None):
            return super().extract_str(url + "m", include_psl_private_domains, session)

    assert Tool(cache_dir=None, suffix_list_urls=())("a.co").suffix == "com"


@pytest.mark.parametrize(
    "copied", [copy.deepcopy, copy.copy, lambda tool: pickle.loads(pickle.dumps(tool))], ids=["deep", "copy", "pickle"]
)
def test_copies(tool: tldextract.TLDExtract, copied: typing.Any):
    other = copied(tool)
    assert is_done_by_rust(other, "a.co.uk")
    assert other("a.co.uk") == tool("a.co.uk")


def test_arguments(tool: tldextract.TLDExtract):
    class Text(str):
        def find(self, *arguments):
            return -1

    assert tool(Text("http://a.com")).domain == "http"
    assert tool("a.blogspot.com", include_psl_private_domains=1).is_private
    assert tool.extract_urllib(urllib.parse.urlsplit("http://a.com")) == tool("a.com")
    with pytest.raises(TypeError):
        tool(b"a.com")
    with pytest.raises(AttributeError):
        tool(None)
    with pytest.raises(AttributeError, match="'int' object has no attribute 'split'"):
        tldextract.TLDExtract(cache_dir=None, suffix_list_urls=(), extra_suffixes=[1])("a.com")


def test_libraries_that_are_loaded_later():
    assert cache.requests is suffix_list.requests is module.requests is requests
    assert module.idna.__name__ == "idna"
    assert isinstance(cache.FileLock, type) and isinstance(suffix_list.FileAdapter, type)
    assert typing.get_type_hints(tldextract.extract)["session"] == typing.Optional[requests.Session]
    with mock.patch.object(suffix_list, "requests") as fake:
        assert suffix_list.requests is fake
    assert suffix_list.requests is requests
    with pytest.raises(AttributeError):
        module.FileLock()


def test_signatures():
    assert str(inspect.signature(tldextract.extract)).startswith(
        "(url: 'str', include_psl_private_domains: 'bool | None'"
    )
    assert tldextract.extract.__wrapped__ == module.TLD_EXTRACTOR.__call__
    assert tldextract.extract.__module__ == "oxiport_tldextract.tldextract"


def test_examples_in_the_documentation(tmp_path: Path):
    finder, parser = doctest.DocTestFinder(parser=doctest.DocTestParser()), doctest.DocTestRunner()
    tool = tldextract.TLDExtract(cache_dir=str(tmp_path), suffix_list_urls=())
    with (
        mock.patch.object(module, "TLD_EXTRACTOR", tool),
        mock.patch.object(tldextract.TLDExtract.__init__, "__defaults__", (str(tmp_path), (), True, False, (), None)),
    ):
        for example in finder.find(module, globs=vars(module) | {"tldextract": tldextract}):
            example.examples = [line for line in example.examples if line.source != "import tldextract\n"]
            parser.run(example)
    assert parser.summarize().failed == 0
    assert parser.summarize().attempted > 30


def test_replaced_decoder(tool: tldextract.TLDExtract):
    assert tool("a.xn--p1ai").suffix == "xn--p1ai"
    with mock.patch("idna.decode", side_effect=idna.IDNAError):
        assert tool("a.xn--p1ai").suffix == ""
    assert is_done_by_rust(tool, "a.xn--p1ai")


@pytest.mark.parametrize("error", [KeyboardInterrupt, MemoryError])
def test_error_while_decoding(tool: tldextract.TLDExtract, error: type[BaseException]):
    decode = mock.Mock(side_effect=[error, "рф"])
    with mock.patch("idna.decode", decode), pytest.raises(error):
        tool("a.xn--p1ai")
    assert tool("a.xn--p1ai").suffix == "xn--p1ai"


def test_call_while_decoding(tool: tldextract.TLDExtract):
    real, found = idna.decode, []

    def decode(label: str) -> str:
        if not found:
            found.append(None)
            found.append(tool("b.xn--p1ai").suffix)
        return real(label)

    with mock.patch("idna.decode", decode):
        assert tool("a.xn--p1ai").suffix == found[1] == "xn--p1ai"


def test_changed_result_class(tool: tldextract.TLDExtract):
    options = []

    def note(self: typing.Any, **parts: typing.Any) -> None:
        options.append(sorted(parts))

    with mock.patch.object(tldextract.ExtractResult, "__init__", note):
        tool("a.com")
    assert options == [["domain", "is_private", "registry_suffix", "subdomain", "suffix"]]


def test_changed_trie_class():
    add_suffix = module.Trie.add_suffix

    def add(self: typing.Any, suffix: str, is_private: bool = False) -> None:
        add_suffix(self, suffix.replace("com", "new"), is_private)

    tool = tldextract.TLDExtract(cache_dir=None, suffix_list_urls=())
    with mock.patch.object(module.Trie, "add_suffix", add):
        assert tool("a.new").suffix == "new"
    assert (tool("a.new").suffix, tool("a.com").suffix) == ("new", "")


def test_tries_do_not_follow_the_lists(tool: tldextract.TLDExtract):
    extractor = tool._extractor
    extractor.private_tlds.append("example.com")
    assert "example" not in extractor.tlds_incl_private_trie.matches["com"].matches
    assert not tool("a.example.com", include_psl_private_domains=True).is_private
    assert not pickle.loads(pickle.dumps(tool))("a.example.com", include_psl_private_domains=True).is_private


def test_copied_extractor_shares_its_tries(tool: tldextract.TLDExtract):
    copied = copy.copy(tool._extractor)
    copied.tlds_excl_private_trie.add_suffix("new")
    assert tool("a.new").suffix == "new"
    assert vars(copied).keys() == vars(tool._extractor).keys()


def test_very_long_suffix(tmp_path: Path):
    label = "".join(chr(0x4E00 + i) for i in range(1001))
    tool = tldextract.TLDExtract(cache_dir=None, suffix_list_urls=(), extra_suffixes=[label])
    assert tool(f"a.{label}").suffix == label
    assert not is_done_by_rust(tool, "a.xn--p1ai")


def test_annotations():
    assert "key: str | dict[str, " in str(inspect.signature(cache.DiskCache.get))
    assert typing.get_type_hints(suffix_list.get_suffix_lists)["session"] == typing.Optional[requests.Session]


def test_loggers():
    code = "import oxiport_tldextract, logging; print('filelock' in logging.root.manager.loggerDict)"
    assert subprocess.run([sys.executable, "-c", code], capture_output=True, check=True).stdout.strip() == b"True"
