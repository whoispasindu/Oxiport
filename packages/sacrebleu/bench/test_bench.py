"""Benchmarks for corpus BLEU, chrF, chrF++, TER, sentence BLEU, and cached references."""

import random

import pytest

import oxiport_sacrebleu as port

WORDS = [
    "the",
    "quick",
    "brown",
    "fox",
    "jumps",
    "over",
    "lazy",
    "dog",
    "translation",
    "system",
    "evaluates",
    "scores",
    "quickly",
    "accurately",
    "across",
    "many",
    "sentences",
    "with",
    "punctuation",
    "numbers",
    "2026",
    "3.14",
    "Jim's",
    "model",
    "report",
    "market",
    "energy",
    "policy",
    "city",
    "weather",
]


@pytest.fixture(scope="session")
def original():
    return pytest.importorskip("sacrebleu")


def make_corpus(count):
    rng = random.Random(42)
    hyps = []
    ref1 = []
    ref2 = []
    for _ in range(count):
        n = rng.randint(10, 24)
        base = [rng.choice(WORDS) for _ in range(n)]
        h = list(base)
        r2 = list(base)
        if n > 4:
            h[2], h[4] = h[4], h[2]
            h[0] = rng.choice(WORDS)
            r2[1] = rng.choice(WORDS)
        hyps.append(" ".join(h) + ".")
        ref1.append(" ".join(base) + ".")
        ref2.append(" ".join(r2) + ".")
    return hyps, [ref1, ref2]


CORPORA = {
    200: make_corpus(200),
    2000: make_corpus(2000),
}


@pytest.mark.parametrize("which", ["original", "port"])
@pytest.mark.parametrize("size", [200, 2000])
@pytest.mark.parametrize("metric", ["bleu", "chrf", "chrfpp", "ter", "bleu_cached"])
def test_bench_corpus(benchmark, original, which, size, metric):
    lib = port if which == "port" else original
    hyps, refs = CORPORA[size]
    if metric == "bleu":
        m = lib.metrics.BLEU()
        benchmark(m.corpus_score, hyps, refs)
    elif metric == "chrf":
        m = lib.metrics.CHRF()
        benchmark(m.corpus_score, hyps, refs)
    elif metric == "chrfpp":
        m = lib.metrics.CHRF(word_order=2)
        benchmark(m.corpus_score, hyps, refs)
    elif metric == "ter":
        m = lib.metrics.TER()
        benchmark(m.corpus_score, hyps, refs)
    else:
        m = lib.metrics.BLEU(references=refs)
        benchmark(m.corpus_score, hyps, None)


@pytest.mark.parametrize("which", ["original", "port"])
def test_bench_sentence_bleu(benchmark, original, which):
    lib = port if which == "port" else original
    m = lib.metrics.BLEU(effective_order=True)
    hyp = "The dog bit the man, and the man had just bitten him."
    refs = ["The dog bit the man, and the man bit him first."]
    benchmark(m.sentence_score, hyp, refs)
