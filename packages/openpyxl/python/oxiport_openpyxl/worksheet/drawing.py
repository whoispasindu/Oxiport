# Copyright (c) 2010-2024 openpyxl

from oxiport_openpyxl.descriptors.serialisable import Serialisable
from oxiport_openpyxl.descriptors.excel import Relation


class Drawing(Serialisable):

    tagname = "drawing"

    id = Relation()

    def __init__(self, id=None):
        self.id = id
