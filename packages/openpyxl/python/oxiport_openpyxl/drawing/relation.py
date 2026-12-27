# Copyright (c) 2010-2024 openpyxl

from oxiport_openpyxl.xml.constants import CHART_NS

from oxiport_openpyxl.descriptors.serialisable import Serialisable
from oxiport_openpyxl.descriptors.excel import Relation


class ChartRelation(Serialisable):

    tagname = "chart"
    namespace = CHART_NS

    id = Relation()

    def __init__(self, id):
        self.id = id
