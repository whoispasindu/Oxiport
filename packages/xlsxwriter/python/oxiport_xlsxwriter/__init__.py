#
# SPDX-License-Identifier: BSD-2-Clause
#
# Copyright (c) 2013-2026, John McNamara, jmcnamara@cpan.org
#
__version__ = "3.3.7"
__VERSION__ = __version__
from oxiport_xlsxwriter import _fast
from oxiport_xlsxwriter.workbook import Workbook

_fast.start()
__oxiport_version__ = _fast.__oxiport_version__

__all__ = ["Workbook"]
