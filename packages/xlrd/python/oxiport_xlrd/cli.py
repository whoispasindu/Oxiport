"""Command line entry point for runxlrd."""

import runpy


def run():
    """Run the script in its own main module."""
    runpy.run_module("oxiport_xlrd.runxlrd", run_name="__main__", alter_sys=True)
