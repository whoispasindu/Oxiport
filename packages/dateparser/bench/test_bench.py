from __future__ import annotations

import subprocess
import sys
from types import ModuleType
from typing import Any

import dateparser
import dateparser.search
import pytest

import oxiport_dateparser
import oxiport_dateparser.search

MODULES: dict[str, ModuleType] = {"original": dateparser, "oxiport": oxiport_dateparser}
PARAGRAPH = (
    "Our kickoff meeting took place on January 15, 2024 at 9:30 AM in the main office. "
    "We agreed to deliver the first milestone by March 1, 2024 and review progress again "
    "3 days ago before the final launch scheduled for June 30, 2024."
)


@pytest.fixture(params=MODULES)
def library(request: pytest.FixtureRequest) -> ModuleType:
    return MODULES[request.param]


def test_parse_iso_en(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "parse ISO date (en)"
    benchmark(library.parse, "2024-06-15", languages=["en"])


def test_parse_long_en(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "parse long English date with time (en)"
    benchmark(library.parse, "Wednesday, June 15, 2024 at 3:45:30 PM", languages=["en"])


def test_parse_relative_en(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "parse relative date (en)"
    benchmark(library.parse, "3 days ago", languages=["en"])


def test_parse_timezone_en(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "parse date with timezone (en)"
    benchmark(library.parse, "15 June 2024 14:30:00 EST", languages=["en"])


def test_parse_fr(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "parse native date (fr)"
    benchmark(library.parse, "15 juin 2024 14:30", languages=["fr"])


def test_parse_ru(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "parse native date (ru)"
    benchmark(library.parse, "15 \u0438\u044e\u043d\u044f 2024 14:30", languages=["ru"])


def test_parse_en_no_languages(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "parse English date (no languages)"
    benchmark(library.parse, "June 15, 2024")


def test_parse_zh_no_languages(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "parse Chinese date (no languages)"
    benchmark(library.parse, "2024\u5e746\u670815\u65e5")


def test_parse_non_date_no_languages(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "parse non-date text (no languages)"
    benchmark(library.parse, "this text does not contain any date at all")


def test_parse_date_formats(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "parse with date_formats (original Python code)"
    benchmark(library.parse, "15/06/2024", date_formats=["%d/%m/%Y"], languages=["en"])


def test_parse_fraction_en(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "parse fractional relative date (original Python code)"
    benchmark(library.parse, "1.5 hours ago", languages=["en"])


def test_search_dates_en(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "search_dates paragraph (en)"
    benchmark(library.search.search_dates, PARAGRAPH, languages=["en"])


def test_import_new_process(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "import in new process"
    code = f"import {library.__name__}"
    benchmark(subprocess.run, [sys.executable, "-c", code], check=True)
