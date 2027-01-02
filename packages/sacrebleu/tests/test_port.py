"""Exercise the native paths, reference cache, guards, and Python fallbacks."""

import copy
import pickle
from collections import Counter

import pytest

import oxiport_sacrebleu as port
from oxiport_sacrebleu import _fast
from oxiport_sacrebleu.metrics import BLEU, CHRF, TER, bleu, chrf, lib_ter, ter
from oxiport_sacrebleu.metrics._references import References
from oxiport_sacrebleu.tokenizers import tokenizer_13a, tokenizer_char, tokenizer_re, tokenizer_ter

HYPS = [
    "The dog bit the man.",
    "It wasn't surprising.",
    "The man had just bitten him.",
]
REFS = [
    ["The dog bit the man.", "It was not unexpected.", "The man bit him first."],
    ["The dog had bit the man.", "No one was surprised.", "The man had bitten the dog."],
]


def test_versions_and_types():
    assert port.__version__ == "2.6.0"
    assert port.__oxiport_version__ == "0.1.0"
    assert BLEU.__module__ == "oxiport_sacrebleu.metrics.bleu"
    assert CHRF.__module__ == "oxiport_sacrebleu.metrics.chrf"
    assert TER.__module__ == "oxiport_sacrebleu.metrics.ter"


def test_bleu_native_statistics_and_warnings(caplog):
    metric = BLEU()
    made = _fast.library.statistics(metric, HYPS, REFS)
    assert made == (
        [
            [6, 6, 6, 5, 4, 3, 6, 5, 4, 3],
            [4, 5, 2, 0, 0, 0, 4, 3, 2, 1],
            [7, 7, 6, 2, 1, 0, 7, 6, 5, 4],
        ],
        0,
    )
    assert metric.num_refs == 2
    assert f"{metric.corpus_score(HYPS, REFS).score:.4f}" == "48.5308"

    tok_hyps = ["a b ."] * 100
    tok_refs = [["a b ."] * 100]
    assert _fast.library.statistics(BLEU(force=False), tok_hyps, tok_refs)[1] == 100
    assert _fast.library.statistics(BLEU(force=True), tok_hyps, tok_refs)[1] == 0
    with caplog.at_level("WARNING", logger="sacrebleu"):
        BLEU(force=False).corpus_score(tok_hyps, tok_refs)
    assert any("100 lines" in rec.message for rec in caplog.records)


def test_bleu_variable_refs_zip_and_tokenizers():
    metric = BLEU()
    refs = [["a b", None, "c d"], ["a b", "e f", "c d"]]
    made = _fast.library.statistics(metric, ["a b"], refs)
    assert made == ([[2, 2, 2, 1, 0, 0, 2, 1, 0, 0]], 0)
    assert metric.num_refs == -1

    short = BLEU()
    assert _fast.library.statistics(short, ["a", "b"], [["a"], ["a", "b"]]) == (
        [[1, 1, 1, 0, 0, 0, 1, 0, 0, 0]],
        0,
    )
    assert short.num_refs == 2

    assert f"{BLEU(tokenize='none').corpus_score(HYPS, REFS).score:.4f}" == "49.1920"
    assert f"{BLEU(tokenize='intl').corpus_score(HYPS, REFS).score:.4f}" == "43.9162"
    assert _fast.library.statistics(BLEU(tokenize="char"), ["ab"], [["ab"]]) == (
        [[2, 2, 2, 1, 0, 0, 2, 1, 0, 0]],
        0,
    )
    assert _fast.library.statistics(BLEU(lowercase=True), ["ÄÖÜ"], [["äöü"]]) == (
        [[1, 1, 1, 0, 0, 0, 1, 0, 0, 0]],
        0,
    )


def test_chrf_native_statistics():
    metric = CHRF(char_order=3, word_order=2, beta=2, lowercase=True)
    made = _fast.library.statistics(metric, ["Hello, world!"], [["hello, world!"]])
    assert made == (
        [
            [
                12,
                12,
                12,
                11,
                11,
                11,
                10,
                10,
                10,
                4,
                4,
                4,
                3,
                3,
                3,
            ]
        ],
        0,
    )
    assert metric.corpus_score(["Hello, world!"], [["hello, world!"]]).score == pytest.approx(100.0)
    assert CHRF(char_order=1, word_order=0, beta=0.5).corpus_score(["ab"], [["abcd"]]).score == pytest.approx(
        250.0 / 3.0
    )


def test_ter_native_and_direct_lib_ter():
    metric = TER()
    made = _fast.library.statistics(metric, ["d e f g h a b c"], [["a b c d e f g h"]])
    assert made == ([[1, 8.0]], 0)
    assert type(made[0][0][0]) is int
    assert type(made[0][0][1]) is float
    assert metric.corpus_score(["d e f g h a b c"], [["a b c d e f g h"]]).score == pytest.approx(12.5)

    assert _fast.library.ter(["d", "e", "f", "g", "h", "a", "b", "c"], ["a", "b", "c", "d", "e", "f", "g", "h"]) == (
        1,
        8,
    )
    assert _fast.library.ter(["a", "b"], []) == (2, 0)
    assert _fast.library.ter([], ["a", "b"]) == (2, 2)
    assert _fast.library.ter([], []) == (0, 0)

    both = TER(normalized=True, no_punct=True)
    assert both.corpus_score(["jim 's car"], [["Jim's. car"]]).score == 0.0

    asian = TER(normalized=True, asian_support=True)
    assert asian.corpus_score(["美 众 院"], [["美众院"]]).score == 0.0


def test_direct_tokenizer_hooks():
    t13a = tokenizer_13a.Tokenizer13a()
    tre = tokenizer_re.TokenizerRegexp()
    tchar = tokenizer_char.TokenizerChar()
    tter = tokenizer_ter.TercomTokenizer(normalized=True)

    assert _fast.library.tokenize_13a(t13a, "It wasn't 3.14-2.") == "It wasn't 3.14 - 2 ."
    assert t13a("It wasn't 3.14-2.") == "It wasn't 3.14 - 2 ."
    assert _fast.library.tokenize_re(tre, "1999.") == "1999."
    assert tre("1999.") == "1999."
    assert _fast.library.tokenize_char(tchar, "a b") == "a   b"
    assert tchar("a b") == "a   b"
    assert _fast.library.tokenize_tercom(tter, "Jim's car.") == "jim 's car ."
    assert tter("Jim's car.") == "jim 's car ."
    assert _fast.library.tokenize_tercom(tokenizer_ter.TercomTokenizer(asian_support=True), "abc") is None


def test_reference_cache_lazy_and_materialization():
    metric = BLEU(references=REFS)
    cache = metric._ref_cache
    assert type(cache) is References
    assert cache._items is None
    assert bool(cache) is True
    assert cache._items is None
    assert _fast.library.statistics(metric, HYPS, None) is not None
    assert cache._items is None

    assert len(cache) == 3
    assert cache._items is not None
    assert _fast.library.statistics(metric, HYPS, None) is None
    assert isinstance(cache[0]["ref_ngrams"], Counter)
    assert cache[0]["ref_lens"] == [6, 7]
    assert cache == list(cache)
    assert list(cache) == cache
    assert repr(cache) == repr(list(cache))

    unpickled = pickle.loads(pickle.dumps(cache))
    assert type(unpickled) is list
    assert unpickled == list(cache)
    assert type(copy.copy(cache)) is list
    assert type(copy.deepcopy(cache)) is list

    cache[0]["ref_lens"][0] = 999
    assert metric.corpus_score(HYPS, None).ref_len != 18


def test_cache_invalidation_on_option_change():
    b = BLEU(references=REFS)
    assert _fast.library.statistics(b, HYPS, None) is not None
    b.lowercase = True
    assert _fast.library.statistics(b, HYPS, None) is None

    c = CHRF(references=REFS)
    assert _fast.library.statistics(c, HYPS, None) is not None
    c.beta = 3
    assert _fast.library.statistics(c, HYPS, None) is not None
    c.whitespace = True
    assert _fast.library.statistics(c, HYPS, None) is None

    t = TER(references=REFS)
    assert _fast.library.statistics(t, HYPS, None) is not None
    t.tokenizer._no_punct = True
    assert _fast.library.statistics(t, HYPS, None) is None


def test_decline_rules_and_error_behavior():
    class SubBLEU(BLEU):
        pass

    class SubStr(str):
        pass

    assert _fast.library.statistics(SubBLEU(), HYPS, REFS) is None
    assert _fast.library.statistics(BLEU(), [SubStr("a")], [["a"]]) is None
    assert _fast.library.statistics(BLEU(), ["\ud800"], [["a"]]) is None
    assert _fast.library.statistics(BLEU(), ["a"], []) is None
    assert _fast.library.statistics(BLEU(), ["a"], [[None]]) is None
    assert _fast.library.statistics(BLEU(max_ngram_order=True), ["a"], [["a"]]) is None
    assert _fast.library.statistics(BLEU(max_ngram_order=100), ["a"], [["a"]]) is None
    assert _fast.library.statistics(CHRF(beta=True), ["a"], [["a"]]) is None
    assert _fast.library.statistics(CHRF(beta=float("nan")), ["a"], [["a"]]) is None
    assert _fast.library.statistics(CHRF(char_order=0, word_order=0), ["a"], [["a"]]) is None

    with pytest.raises(RuntimeError, match="No references provided") as err:
        BLEU().corpus_score(HYPS, None)
    assert err.value.__context__ is None


def test_guards_and_instance_shadowing(monkeypatch):
    monkeypatch.setattr("builtins._", 1, raising=False)
    monkeypatch.setattr(BLEU, "__doc__", "Changed doc.")
    assert _fast.library.statistics(BLEU(), HYPS, REFS) is not None

    metric = BLEU()
    metric._preprocess_segment = lambda s: "forced"
    assert _fast.library.statistics(metric, ["a"], [["b"]]) is None
    assert metric.corpus_score(["a"], [["b"]]).sys_len == 1

    with monkeypatch.context() as mp:
        mp.setattr(bleu, "extract_all_word_ngrams", lambda s, a, b: (Counter(), 0))
        assert _fast.library.statistics(BLEU(), HYPS, REFS) is None

    with monkeypatch.context() as mp:
        mp.setattr(lib_ter, "_MAX_SHIFT_SIZE", 2)
        assert _fast.library.ter(["a"], ["a"]) is None
        assert _fast.library.statistics(TER(), ["a"], [["a"]]) is None

    with monkeypatch.context() as mp:
        mp.setattr(ter, "translation_edit_rate", lambda h, r: (0, 1))
        assert _fast.library.statistics(TER(), ["a"], [["b"]]) is None
        assert TER().corpus_score(["a"], [["b"]]).score == 0.0

    with monkeypatch.context() as mp:
        mp.setattr(chrf.CHRF, "_PUNCTS", set(chrf.CHRF._PUNCTS))
        assert _fast.library.statistics(CHRF(), ["a"], [["a"]]) is None

    CHRF._PUNCTS.add("§")
    try:
        assert _fast.library.statistics(CHRF(), ["a"], [["a"]]) is None
    finally:
        CHRF._PUNCTS.remove("§")
    assert _fast.library.statistics(CHRF(), ["a"], [["a"]]) is not None

    tok = tokenizer_13a.Tokenizer13a()
    tok._post_tokenizer = object()
    assert _fast.library.tokenize_13a(tok, "hi") is None

    rtok = tokenizer_re.TokenizerRegexp()
    rtok._re = ()
    assert _fast.library.tokenize_re(rtok, "hi") is None
