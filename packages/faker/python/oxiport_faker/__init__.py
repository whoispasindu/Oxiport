from oxiport_faker.factory import Factory
from oxiport_faker.generator import Generator
from oxiport_faker.proxy import Faker

VERSION = "40.83.0"
__version__ = VERSION
from oxiport_faker._live import __version__ as __oxiport_version__

__all__ = ("Factory", "Generator", "Faker")
