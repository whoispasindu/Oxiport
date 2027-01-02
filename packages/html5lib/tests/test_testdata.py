"""Run the upstream html5lib-tests data files with the original checking classes."""

import importlib
import json
import sys
import warnings
from pathlib import Path

import pytest

_HERE = Path(__file__).parent
_UPSTREAM = _HERE / "upstream"
_TESTDATA = _UPSTREAM / "html5lib_port" / "tests" / "testdata"
_TREE_DIR = _TESTDATA / "tree-construction"
_TOK_DIR = _TESTDATA / "tokenizer"
_KNOWN_FILE = _HERE / "known_failures.txt"

_TREE_FILES = sorted(_TREE_DIR.rglob("*.dat"))
_TOK_FILES = sorted(_TOK_DIR.rglob("*.test"))


def _load_upstream():
    upstream_str = str(_UPSTREAM)
    if upstream_str not in sys.path:
        sys.path.insert(0, upstream_str)
    support = importlib.import_module("html5lib_port.tests.support")
    tokenizer = importlib.import_module("html5lib_port.tests.tokenizer")
    tree_construction = importlib.import_module("html5lib_port.tests.tree_construction")
    return support, tokenizer, tree_construction


def _known_failures():
    if not _KNOWN_FILE.exists():
        return set()
    lines = _KNOWN_FILE.read_text(encoding="utf-8").splitlines()
    return {line.strip() for line in lines if line.strip() and not line.lstrip().startswith("#")}


def _run_item(item, case_id, failures):
    try:
        item.runtest()
    except pytest.skip.Exception:
        return
    except Exception as exc:
        failures.append(f"{case_id}: {type(exc).__name__}: {exc}")


@pytest.mark.parametrize("path", _TREE_FILES, ids=lambda p: p.relative_to(_TESTDATA).as_posix())
def test_tree_construction(path):
    support, _, tree_construction = _load_upstream()
    known = _known_failures()
    rel = path.relative_to(_TESTDATA).as_posix()
    failures = []
    tests = support.TestData(str(path), "data")
    for idx, case in enumerate(tests):
        for tree_name, tree_apis in sorted(support.treeTypes.items()):
            if tree_apis is None:
                continue
            if "adapter" not in tree_apis:
                for ns in (True, False):
                    ns_label = "namespaced" if ns else "void-namespace"
                    case_id = f"{rel}::{idx}::{tree_name}::parser::{ns_label}"
                    if case_id in known:
                        continue
                    item = object.__new__(tree_construction.ParserTest)
                    item.test = case
                    item.treeClass = tree_apis["builder"]
                    item.namespaceHTMLElements = ns
                    _run_item(item, case_id, failures)
            case_id = f"{rel}::{idx}::{tree_name}::treewalker"
            if case_id in known:
                continue
            item = object.__new__(tree_construction.TreeWalkerTest)
            item.test = case
            item.treeAPIs = tree_apis
            _run_item(item, case_id, failures)
    assert not failures, "\n\n".join(failures[:20])


@pytest.mark.parametrize("path", _TOK_FILES, ids=lambda p: p.relative_to(_TESTDATA).as_posix())
def test_tokenizer(path):
    _, tokenizer, _ = _load_upstream()
    known = _known_failures()
    rel = path.relative_to(_TESTDATA).as_posix()
    failures = []
    data = json.loads(path.read_text(encoding="utf-8"))
    for idx, case in enumerate(data.get("tests", ())):
        if "initialStates" not in case:
            case["initialStates"] = ["Data state"]
        if "doubleEscaped" in case:
            case = tokenizer.unescape(case)
        if case["input"] is None:
            continue
        for raw_state in case["initialStates"]:
            initial_state = tokenizer.capitalize(raw_state)
            case_id = f"{rel}::{idx}::{initial_state}"
            if case_id in known:
                continue
            item = object.__new__(tokenizer.TokenizerTest)
            item.test = case
            item.initialState = initial_state
            with warnings.catch_warnings():
                _run_item(item, case_id, failures)
    assert not failures, "\n\n".join(failures[:20])
