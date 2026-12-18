# Releasing a package

Pushing a tag such as `pyspellchecker-v0.1.0` builds, tests and publishes that package to PyPI. A version can never be
uploaded twice, so run the build-only check first.

## Once per package

1. On PyPI, open [Publishing](https://pypi.org/manage/account/publishing/) and add a pending GitHub publisher:

   | Field | Value |
   | --- | --- |
   | PyPI project name | `oxiport-<package>` |
   | Owner | `whoispasindu` |
   | Repository name | `Oxiport` |
   | Workflow name | `release.yml` |
   | Environment name | `pypi` |

   This does not reserve the name. Only the first upload does.

2. On GitHub, under Settings → Environments, the `pypi` environment must exist with yourself as required reviewer. Every
   upload then waits for your approval. This is needed only once for the whole repository.

## Every release

1. Set the same version in `pyproject.toml`, `Cargo.toml` and `info.py`, then run `cargo check` to update `Cargo.lock`.
2. Merge to `main` and wait for CI.
3. Run the **Release** workflow by hand on `main`. It builds and tests every file without publishing.
4. Tag that commit and push the tag:

   ```sh
   git tag pyspellchecker-v0.1.0
   git push origin pyspellchecker-v0.1.0
   ```

5. Approve the `pypi` deployment in the workflow run.
6. After the first release, set `published` to `true` in `site/data/tools.json`.
