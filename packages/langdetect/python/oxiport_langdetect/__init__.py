from . import detector
from .detector_factory import PROFILES_DIRECTORY, DetectorFactory, detect, detect_langs
from ._live import __version__ as __oxiport_version__
from .lang_detect_exception import LangDetectException
