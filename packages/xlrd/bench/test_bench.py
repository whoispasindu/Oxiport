"""Benchmarks for opening workbooks and consuming their rows."""

from io import BytesIO

import pytest
import xlwt

import oxiport_xlrd as port


@pytest.fixture(scope="session")
def original():
    return pytest.importorskip("xlrd")


@pytest.fixture(params=["original", "port"])
def module(request):
    return port if request.param == "port" else request.getfixturevalue("original")


def data(rows, columns, mode="mixed"):
    book = xlwt.Workbook()
    sheet = book.add_sheet("Data")
    for i in range(rows):
        for j in range(columns):
            n = i * columns + j
            if mode == "numbers":
                value = n
            elif mode == "strings":
                value = f"Row {n}"
            else:
                value = (n, n + 0.123456, "résumé", bool(i % 2))[j % 4]
            sheet.write(i, j, value)
    output = BytesIO()
    book.save(output)
    return output.getvalue()


@pytest.fixture(scope="module", params=[(1, 1), (100, 10), (1000, 20)], ids=["tiny", "medium", "large"])
def contents(request):
    return data(*request.param)


def test_open(benchmark, module, contents):
    benchmark(module.open_workbook, file_contents=contents)


@pytest.mark.parametrize("mode", ["numbers", "strings"])
def test_open_large(benchmark, module, mode):
    benchmark(module.open_workbook, file_contents=data(1000, 20, mode))


def test_open_formatted(benchmark, module, contents):
    benchmark(module.open_workbook, file_contents=contents, formatting_info=True, ragged_rows=True)


@pytest.mark.parametrize("method", ["row_values", "row_types", "row"])
def test_rows(benchmark, module, contents, method):
    sheet = module.open_workbook(file_contents=contents).sheet_by_index(0)
    get = getattr(sheet, method)
    benchmark(lambda: [get(i) for i in range(sheet.nrows)])


def test_iterate(benchmark, module, contents):
    sheet = module.open_workbook(file_contents=contents).sheet_by_index(0)
    benchmark(lambda: list(sheet.get_rows()))
