from importlib.metadata import PackageNotFoundError, version

__version__ = "20260107"
try:
    __oxiport_version__ = version("oxiport-pdfminer-six")
except PackageNotFoundError:
    __oxiport_version__ = "0.1.0"

if __name__ == "__main__":
    print(__version__)
