# Releasing a package

Merging a pull request that sets a new version releases that package. Every pull request that changes a package first
builds and tests all its wheels, so a release is only a merge away.

[UPDATING.md](UPDATING.md) explains how to follow a new version of an original.

## Once per package

1. On PyPI, open [Publishing](https://pypi.org/manage/account/publishing/) and add a pending GitHub publisher:

   | Field | Value |
   | --- | --- |
   | PyPI project name | `oxiport-<package>` |
   | Owner | `whoispasindu` |
   | Repository name | `Oxiport` |
   | Workflow name | `release.yml` |
   | Environment name | `pypi` |

   Do this before merging the package's first pull request, because the merge releases it. This does not reserve the
   name. Only the first upload does.

   PyPI accepts only one pending publisher at a time for this repository, because all packages share the workflow and the
   environment. Release one new package before adding the publisher of the next one.

2. On GitHub, under Settings → Environments, the `pypi` environment must exist with yourself as required reviewer. Every
   upload then waits for your approval. This is needed only once for the whole repository.

## Every release

1. Set the same version in `pyproject.toml` and `Cargo.toml` (and as `__oxiport_version__` in num2words' `__init__.py`),
   then run `cargo check` to update `Cargo.lock`. `__version__` is always the version of the original. Describe the
   release at the top of `site/data/releases/<package>.json`, without a date.
2. Open a pull request. The **Release** workflow builds and tests every wheel without publishing.
3. Merge it. The **Release** workflow on `main` finds the version that has no tag yet, builds and tests it again, and
   waits for you.
4. Approve the `pypi` deployment in that run. After the upload it tags the commit, for example `inflect-v0.1.0`, and
   sets `published` to `true` in `site/data/tools.json`. It also writes the date into `site/data/releases/`, which
   makes the release appear in the website's history.

If you merge again before a release has finished, the next run includes that package too. Files that are already on PyPI
are skipped, and the run that finishes adds any missing tags. Merging a change to `release.yml` starts such a run too.

Pushing a tag by hand still works the same way. To build a package without publishing, run the **Release** workflow by
hand and pick the package.

## What a pull request checks

`scripts/release.py` plans both workflows, so a new package needs no change to them. The Python versions to test come
from `requires-python` in the package's `pyproject.toml`, which must look like `>=3.10`.

If the original tests need sample files that should not be in this repository, add the package to `scripts/samples.py`.
The workflows run it for every package.

| Change | CI tests and benchmarks | Release builds |
| --- | --- | --- |
| Files in `packages/<name>/` | that package | that package |
| `Cargo.lock` | packages whose crates changed | none |
| `Cargo.toml`, `rust-toolchain.toml`, `ci.yml`, `test.yml` or the pytest options in `pyproject.toml` | all | none |
| `release.yml` | none | chardet, exifread, pygments and xlrd |
| `scripts/release.py` | all | chardet, exifread, pygments and xlrd |
| Anything else, such as the website | none | none |

GitHub allows 256 jobs in one matrix. So the tests have one matrix for each system, and a change to the release files
builds only the four packages that need sample files.

A push to `main` always tests all packages. A newer commit in a pull request cancels the runs of the older one. Release
runs on `main` and for tags are never cancelled.
