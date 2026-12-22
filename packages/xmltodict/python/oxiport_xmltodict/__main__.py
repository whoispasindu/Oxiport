"""Writes the items of the document on standard input to standard output with `marshal`."""

from __future__ import annotations

import marshal
import sys
from typing import Any

from oxiport_xmltodict import parse


def main() -> None:
    """Read the depth of the items from the command line and write each item with its path."""
    stdin = sys.stdin.buffer
    stdout = sys.stdout.buffer

    (argument,) = sys.argv[1:]
    item_depth = int(argument)

    def handle_item(path: Any, item: Any) -> bool:
        marshal.dump((path, item), stdout)
        return True

    try:
        root = parse(stdin, item_depth=item_depth, item_callback=handle_item, dict_constructor=dict)
        if item_depth == 0:
            handle_item([], root)
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
