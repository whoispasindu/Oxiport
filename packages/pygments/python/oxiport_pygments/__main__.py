"""
    pygments.__main__
    ~~~~~~~~~~~~~~~~~

    Main entry point for ``python -m pygments``.

    :copyright: Copyright 2006-present by the Pygments team, see AUTHORS.
    :license: BSD, see LICENSE for details.
"""

import sys
import oxiport_pygments.cmdline

try:
    sys.exit(oxiport_pygments.cmdline.main(sys.argv))
except KeyboardInterrupt:
    sys.exit(1)
