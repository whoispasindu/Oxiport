"""Converts documents with the Rust code, and with the original code where Rust does not know what to do."""

from __future__ import annotations

import sys
import xml.etree.ElementTree as etree

from ._setup import Setup, find_setup
from .inlinepatterns import EvaluatedText
from .util import AtomicString

TYPE_CHECKING = False
if TYPE_CHECKING:
    from collections.abc import Iterator
    from typing import Any

    from .core import Markdown

_ROOM = 400


class Work:
    """One conversion. The original code does what the Rust code does not know."""

    def __init__(self, md: Markdown, source: str) -> None:
        self.md = md
        self.source = source
        self.is_whole = True
        self.output: str | None = None
        self.tree: list[Any] | None = None
        self.post: list[Any] | None = None

    def preprocessors(self) -> Iterator[Any]:
        """Do as much as possible, and give the preprocessors that the original code has to run in between."""
        md = self.md
        setup = None if _is_deep() else find_setup(md)
        if setup is None:
            md.lines = self.source.split("\n")
            yield from md.preprocessors
            return
        text: str | None = self.source
        if not setup.is_normalized and "\x02" in self.source:
            text = None
        position, start, stuck = 0, len(md.htmlStash.rawHtmlBlocks), None
        setup.is_whole = False
        if text is None or not setup.pre:
            md.lines = self.source.split("\n")
        while text is not None and position <= setup.blocks:
            stop = position
            if setup.names[position] and position != stuck:
                found = _run(md, setup, text, position, start)
                if type(found) is dict:
                    _commit(md, setup, found)
                    position, text = found["position"], found["text"]
                    stuck = position if found["is_stuck"] else None
                    if position > setup.blocks:
                        self.leave(setup, position - setup.blocks - 1, text)
                        return
                    continue
                stop = min(found, setup.blocks)
            if position == 0:
                md.lines = text.split("\n")
            self.is_whole = False
            yield from setup.pre[position : stop + 1]
            position = stop + 1
            text = _join(md.lines) if setup.is_current(md) else None
        yield from setup.pre[position:]

    def leave(self, setup: Setup, index: int, output: str | None) -> None:
        """Tell the original code where to go on."""
        if output is None:
            self.tree = setup.tree[index:]
        else:
            self.output, self.post = output, setup.post[index - len(setup.tree) - 1 :]
            setup.is_whole = self.is_whole and not self.post


def _is_deep() -> bool:
    """Whether little is left of the stack, which changes what the original does."""
    try:
        sys._getframe(max(sys.getrecursionlimit() - _ROOM, 0))
    except ValueError:
        return False
    return True


def _join(lines: Any) -> str | None:
    if type(lines) is not list or any(type(line) is not str for line in lines):
        return None
    return "\n".join(lines)


def _run(md: Markdown, setup: Setup, text: str | None, position: int, start: int) -> dict[str, Any] | int:
    """Run the Rust code. Gives the number of the step that it could not do if it had to stop."""
    memory = _memory(md, setup, position, start)
    if memory is None or text is None:
        return len(setup.names)
    try:
        return setup.plan.run(text, memory)
    except (TypeError, UnicodeEncodeError, OverflowError):
        return len(setup.names)


def _memory(md: Markdown, setup: Setup, position: int, start: int) -> dict[str, Any] | None:
    """What the object remembers from before, or nothing if that is more than the Rust code can use."""
    stash, notes, emphasis = md.htmlStash, setup.notes, setup.emphasis
    if stash.html_counter != len(stash.rawHtmlBlocks) or md.parser.state:
        return None
    if emphasis is not None and (emphasis.cache or emphasis.regions):
        return None
    if notes is not None and (notes.footnotes or notes.footnote_order or notes.found_refs or notes.used_refs):
        return None
    if notes is not None and notes.last_refs:
        return None
    return {
        "position": position,
        "stashed": start,
        "blocks": stash.rawHtmlBlocks[start:],
        "references": list(md.references.items()),
        "abbreviations": list(setup.abbreviations.items()) if setup.abbreviations else [],
        "prefix": notes.unique_prefix if notes is not None and notes.getConfig("UNIQUE_IDS") else None,
        "start": setup.lists.STARTSWITH if setup.lists is not None else "",
        "remainder": emphasis.remainder if emphasis is not None else None,
    }


def _commit(md: Markdown, setup: Setup, found: dict[str, Any]) -> None:
    """Leave the object as the original would."""
    stash = md.htmlStash
    stash.rawHtmlBlocks += found["stash"]
    stash.html_counter = len(stash.rawHtmlBlocks)
    if found["lines"] is not None:
        md.lines = found["lines"].split("\n")
    if "tree" not in found:
        return
    md.parser.root = LazyRoot(found["tree"])
    for name, value in found["references"].items():
        if md.references.get(name) != value:
            md.references[name] = value
    if setup.lists is not None and found["start"] != setup.lists.STARTSWITH:
        setup.lists.STARTSWITH = found["start"]
    if setup.emphasis is not None:
        setup.emphasis.remainder = found["remainder"]
        setup.inline.parent_map = {}
        setup.inline.stashed_nodes = {}
    if setup.abbreviations is not None and list(setup.abbreviations.items()) != list(found["abbreviations"].items()):
        setup.abbreviations.clear()
        setup.abbreviations.update(found["abbreviations"])
    if "notes" in found:
        notes = setup.notes
        notes.footnote_order += found["notes"].pop("footnote_order")
        for name, value in found["notes"].items():
            getattr(notes, name).update(value)
    if "toc" in found:
        md.toc_tokens = found["tokens"]
        md.toc = found["toc"]


class LazyRoot:
    """A finished tree that becomes elements when somebody asks for them."""

    def __init__(self, document: Any) -> None:
        self.document = document
        self.root: etree.Element | None = None

    def get(self) -> etree.Element:
        """The root of the tree."""
        if self.root is None:
            self.root = self.document.element(etree.Element, AtomicString, EvaluatedText)
        return self.root

    def __reduce__(self) -> tuple[Any, ...]:
        return _same, (self.get(),)


def _same(value: Any) -> Any:
    return value
