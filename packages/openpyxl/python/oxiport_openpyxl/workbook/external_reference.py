# Copyright (c) 2010-2024 openpyxl

from oxiport_openpyxl.descriptors.serialisable import Serialisable
from oxiport_openpyxl.descriptors import (
    Sequence
)
from oxiport_openpyxl.descriptors.excel import (
    Relation,
)

class ExternalReference(Serialisable):

    tagname = "externalReference"

    id = Relation()

    def __init__(self, id):
        self.id = id
