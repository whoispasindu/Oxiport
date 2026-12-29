"""Compare oxiport_sacrebleu against the reference sacrebleu on random and edge inputs."""

import importlib
import random

import pytest

import oxiport_sacrebleu as port
from oxiport_sacrebleu.metrics import lib_ter as port_lib_ter
from oxiport_sacrebleu.tokenizers import tokenizer_13a, tokenizer_char, tokenizer_re, tokenizer_ter

TOKENS = [
    "the",
    "dog",
    "bit",
    "man",
    "The",
    "DOG",
    "Jim's",
    "3.14",
    "100-200",
    "1999.",
    "(hi)",
    "a...b",
    "a,b",
    "&quot;",
    "&amp;lt;",
    "&gt;",
    "<skipped>",
    "-\n",
    "\n-",
    "\n",
    ".",
    " .",
    "!",
    "?",
    ";",
    ":",
    "/",
    "\\",
    "[x]",
    "{y}",
    "ÄÖÜ",
    "straße",
    "İSTANBUL",
    "ΑΘΗΝΑΣ",
    "日本語",
    "美众院",
    "りの拳銃",
    "😀",
    "\x1c",
    "\x1f",
    "\u0085",
    "\u3000",
    "",
]


def random_sentence(rng, max_words=10):
    n = rng.randrange(max_words + 1)
    seps = [" ", "  ", "\t", " ", " ", "\x1f"]
    parts = [rng.choice(TOKENS) for _ in range(n)]
    out = ""
    for i, part in enumerate(parts):
        if i:
            out += rng.choice(seps)
        out += part
    if rng.randrange(4) == 0:
        out += rng.choice([" ", " .", "\n", "\x1c"])
    return out


def random_corpus(rng, n_seg, n_refs, allow_none=True):
    hyps = [random_sentence(rng) for _ in range(n_seg)]
    refs = [[random_sentence(rng) for _ in range(n_seg)] for _ in range(n_refs)]
    if allow_none and n_refs > 1:
        for i in range(n_seg):
            if rng.randrange(5) == 0:
                refs[rng.randrange(n_refs)][i] = None
    return hyps, refs


def score_snapshot(metric, score):
    return (
        score.name,
        score.score,
        score.format(),
        metric.get_signature().format(),
        metric.num_refs,
    )


def run_metric(lib, cls_name, kwargs, hyps, refs, use_cache=False):
    cls = getattr(lib.metrics, cls_name)
    if use_cache:
        m = cls(references=refs, **kwargs)
        stats = m._extract_corpus_statistics(hyps, None)
        score = m.corpus_score(hyps, None)
        return stats, score_snapshot(m, score)
    m = cls(**kwargs)
    stats = m._extract_corpus_statistics(hyps, refs)
    score = m.corpus_score(hyps, refs)
    return stats, score_snapshot(m, score)


@pytest.mark.parametrize("seed", [1, 17, 42])
@pytest.mark.parametrize("tokenize", ["13a", "none", "char", "intl", "zh"])
@pytest.mark.parametrize("lowercase", [False, True])
def test_bleu_differential(seed, tokenize, lowercase, original):
    rng = random.Random(seed)
    for n_refs in (1, 3):
        hyps, refs = random_corpus(rng, 12, n_refs)
        kwargs = {
            "tokenize": tokenize,
            "lowercase": lowercase,
            "max_ngram_order": rng.choice([1, 2, 4, 6]),
            "effective_order": bool(rng.randrange(2)),
        }
        assert run_metric(port, "BLEU", kwargs, hyps, refs) == run_metric(original, "BLEU", kwargs, hyps, refs)
        assert run_metric(port, "BLEU", kwargs, hyps, refs, use_cache=True) == run_metric(
            original, "BLEU", kwargs, hyps, refs, use_cache=True
        )


@pytest.mark.parametrize("seed", [3, 19])
@pytest.mark.parametrize("word_order", [0, 2])
@pytest.mark.parametrize("whitespace", [False, True])
@pytest.mark.parametrize("eps_smoothing", [False, True])
def test_chrf_differential(seed, word_order, whitespace, eps_smoothing, original):
    rng = random.Random(seed)
    for n_refs in (1, 3):
        hyps, refs = random_corpus(rng, 12, n_refs)
        kwargs = {
            "char_order": rng.choice([1, 4, 6]),
            "word_order": word_order,
            "beta": rng.choice([1, 2, 3, 0.5]),
            "lowercase": bool(rng.randrange(2)),
            "whitespace": whitespace,
            "eps_smoothing": eps_smoothing,
        }
        assert run_metric(port, "CHRF", kwargs, hyps, refs) == run_metric(original, "CHRF", kwargs, hyps, refs)
        assert run_metric(port, "CHRF", kwargs, hyps, refs, use_cache=True) == run_metric(
            original, "CHRF", kwargs, hyps, refs, use_cache=True
        )


@pytest.mark.parametrize("seed", [5, 29])
@pytest.mark.parametrize("normalized", [False, True])
@pytest.mark.parametrize("no_punct", [False, True])
@pytest.mark.parametrize("case_sensitive", [False, True])
@pytest.mark.parametrize("asian_support", [False, True])
def test_ter_differential(seed, normalized, no_punct, case_sensitive, asian_support, original):
    rng = random.Random(seed)
    hyps, refs = random_corpus(rng, 8, 2)
    kwargs = {
        "normalized": normalized,
        "no_punct": no_punct,
        "case_sensitive": case_sensitive,
        "asian_support": asian_support,
    }
    assert run_metric(port, "TER", kwargs, hyps, refs) == run_metric(original, "TER", kwargs, hyps, refs)
    assert run_metric(port, "TER", kwargs, hyps, refs, use_cache=True) == run_metric(
        original, "TER", kwargs, hyps, refs, use_cache=True
    )


@pytest.mark.parametrize("seed", [7, 101])
def test_lib_ter_differential(seed, original):
    rng = random.Random(seed)
    orig_ter = importlib.import_module("sacrebleu.metrics.lib_ter").translation_edit_rate
    vocab = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"]
    for _ in range(80):
        base = [rng.choice(vocab) for _ in range(rng.randrange(25))]
        hyp = list(base)
        if hyp and rng.randrange(2):
            cut = rng.randrange(len(hyp))
            hyp = hyp[cut:] + hyp[:cut]
        for _ in range(rng.randrange(4)):
            if hyp and rng.randrange(2):
                hyp[rng.randrange(len(hyp))] = rng.choice(vocab)
            else:
                hyp.insert(rng.randrange(len(hyp) + 1), rng.choice(vocab))
        assert port_lib_ter.translation_edit_rate(hyp, base) == orig_ter(hyp, base)


def test_tokenizers_differential(original):
    rng = random.Random(13)
    samples = [random_sentence(rng, 14) for _ in range(120)]
    orig_13a = importlib.import_module("sacrebleu.tokenizers.tokenizer_13a").Tokenizer13a
    orig_re = importlib.import_module("sacrebleu.tokenizers.tokenizer_re").TokenizerRegexp
    orig_char = importlib.import_module("sacrebleu.tokenizers.tokenizer_char").TokenizerChar
    orig_ter = importlib.import_module("sacrebleu.tokenizers.tokenizer_ter").TercomTokenizer
    pairs = [
        (tokenizer_13a.Tokenizer13a(), orig_13a()),
        (tokenizer_re.TokenizerRegexp(), orig_re()),
        (tokenizer_char.TokenizerChar(), orig_char()),
        (
            tokenizer_ter.TercomTokenizer(normalized=True, no_punct=False, case_sensitive=False),
            orig_ter(normalized=True, no_punct=False, case_sensitive=False),
        ),
        (
            tokenizer_ter.TercomTokenizer(normalized=True, no_punct=True, case_sensitive=True),
            orig_ter(normalized=True, no_punct=True, case_sensitive=True),
        ),
    ]
    for s in samples:
        for p_tok, o_tok in pairs:
            assert p_tok(s) == o_tok(s)


def test_rare_and_error_cases_differential(original):
    def call(lib, fn):
        try:
            return ("ok", fn(lib))
        except Exception as exc:
            return ("err", type(exc).__name__, str(exc))

    cases = [
        lambda lib: lib.metrics.BLEU().corpus_score(["a"], None),
        lambda lib: lib.metrics.BLEU()._extract_corpus_statistics(["a"], [[None]]),
        lambda lib: lib.metrics.BLEU().corpus_score(["\ud800"], [["\ud800"]]).score,
        lambda lib: lib.metrics.BLEU().corpus_score(["a", "b"], [["a", "b", "c"], ["a"]]).score,
        lambda lib: lib.metrics.CHRF(char_order=0, word_order=0, eps_smoothing=True).corpus_score(["a"], [["a"]]),
        lambda lib: lib.metrics.TER().corpus_score(["a b"], [["c"], ["d", "e"]]).score,
    ]
    for fn in cases:
        assert call(port, fn) == call(original, fn)
