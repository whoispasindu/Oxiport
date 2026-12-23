"""Whole programs: the version, the command and the output for one page."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import version

import pytest

PAGE = """<html><head><title>A title</title></head><body><article><h1>A heading</h1>
<p>This sentence is long enough to be taken for the text of a page, and it has a comma. It goes on for a while.</p>
<p>Here is <b>more</b> text with <a href="/x">a link</a>, 東京 and R&amp;D.</p><ul><li>one</li><li>two</li></ul>
</article><footer>Copyright</footer></body></html>"""

WORK = f"""
import LIB
for output_format in ["txt", "markdown", "csv", "json", "html", "xml", "xmltei"]:
    print(LIB.extract({PAGE!r}, output_format=output_format, include_links=True))
"""


def run(*arguments: str, page: str = "") -> str:
    command = [sys.executable, "-X", "utf8", "-W", "ignore", *arguments]
    result = subprocess.run(command, input=page.encode(), capture_output=True)
    assert result.returncode == 0, result.stderr
    return result.stdout.decode("utf-8").replace("\r\n", "\n")


def test_version():
    code = "import oxiport_trafilatura as port; print(port.__oxiport_version__, port.__version__)"
    assert run("-c", code).split() == [version("oxiport-trafilatura"), "2.4.0"]


def test_command():
    assert "more text with a link, 東京 and R&D" in run("-m", "oxiport_trafilatura.cli", page=PAGE)
    assert run("-m", "oxiport_trafilatura.cli", "--version").startswith("Trafilatura 2.4.0 ")


def test_same_output_as_the_original():
    pytest.importorskip("trafilatura")
    ours = run("-c", WORK.replace("LIB", "oxiport_trafilatura"))
    assert ours == run("-c", WORK.replace("LIB", "trafilatura"))
