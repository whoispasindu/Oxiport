# Copyright (c) 2010-2024 openpyxl

DEBUG = False

from oxiport_openpyxl.compat.numbers import NUMPY
from oxiport_openpyxl.xml import DEFUSEDXML, LXML
from oxiport_openpyxl.workbook import Workbook
from oxiport_openpyxl.reader.excel import load_workbook as open
from oxiport_openpyxl.reader.excel import load_workbook
import oxiport_openpyxl._constants as constants

# Expose constants especially the version number

__author__ = constants.__author__
__author_email__ = constants.__author_email__
__license__ = constants.__license__
__maintainer_email__ = constants.__maintainer_email__
__url__ = constants.__url__
__version__ = constants.__version__

from oxiport_openpyxl import _fast

__oxiport_version__ = _fast.start()
