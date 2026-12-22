//! Rust core of `oxiport-exifread`.
//!
//! Returns `None` for input it cannot reproduce exactly, and the Python shim then runs the
//! original code.

use std::borrow::Cow;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

mod find;
mod header;
mod home;
mod makernote;
mod source;
mod text;
mod values;

use crate::find::Found;
use crate::header::{DumpIfdArgs, Header, HeaderConfig, Names, Warning};
use crate::source::{Result, Source, Stop};

type ReadOutput<'py> = (Option<Bound<'py, PyDict>>, Bound<'py, PyList>);

struct ReadOptions {
    stop_tag: Option<String>,
    details: bool,
    strict: bool,
    truncate_tags: bool,
    extract_thumbnail: bool,
    builtin_types: bool,
}

/// Fast EXIF reader backed by live Python tag tables.
#[pyclass(frozen)]
pub struct Reader {
    names: Names,
}

#[pymethods]
impl Reader {
    /// Create a new `Reader` holding live references to the objects in `names`.
    #[new]
    fn new(py: Python<'_>, names: &Bound<'_, PyDict>) -> PyResult<Self> {
        Ok(Self {
            names: Names::from_dict(py, names)?,
        })
    }

    /// Parse EXIF metadata from `fh`, returning `None` when declining to Python.
    ///
    /// The tags are `None` when the file has no EXIF block.
    #[allow(clippy::too_many_arguments)]
    fn read<'py>(
        &self,
        py: Python<'py>,
        fh: &Bound<'py, PyAny>,
        stop_tag: &Bound<'py, PyAny>,
        details: &Bound<'py, PyAny>,
        strict: &Bound<'py, PyAny>,
        truncate_tags: &Bound<'py, PyAny>,
        auto_seek: &Bound<'py, PyAny>,
        extract_thumbnail: &Bound<'py, PyAny>,
        builtin_types: &Bound<'py, PyAny>,
    ) -> PyResult<Option<ReadOutput<'py>>> {
        let start_pos = match resolve_start_pos(py, fh, auto_seek) {
            Ok(pos) => pos,
            Err(Stop::Declined) => return Ok(None),
            Err(Stop::Raise(err)) => return Err(err),
        };

        let opts = match parse_options(
            stop_tag,
            details,
            strict,
            truncate_tags,
            extract_thumbnail,
            builtin_types,
        ) {
            Ok(opts) => opts,
            Err(Stop::Declined) => {
                rewind_best_effort(py, fh, start_pos);
                return Ok(None);
            }
            Err(Stop::Raise(err)) => return Err(err),
        };

        match self.read_inner(py, fh, start_pos, &opts) {
            Ok(output) => Ok(Some(output)),
            Err(Stop::Declined) => {
                rewind_best_effort(py, fh, start_pos);
                Ok(None)
            }
            Err(Stop::Raise(err)) => Err(err),
        }
    }
}

impl Reader {
    fn read_inner<'py>(
        &self,
        py: Python<'py>,
        fh: &Bound<'py, PyAny>,
        start_pos: i64,
        opts: &ReadOptions,
    ) -> Result<ReadOutput<'py>> {
        let mut source = Source::new(fh.clone(), start_pos);
        match find::find(&mut source)? {
            Found::Missing(text) => {
                source.finish()?;
                let warn = Warning::Missing(text).to_py_tuple(py)?.into_any();
                let warnings = PyList::new(py, [warn])?;
                Ok((None, warnings))
            }
            Found::Invalid => {
                source.finish()?;
                Ok((None, PyList::empty(py)))
            }
            Found::Exif {
                offset,
                endian,
                fake,
            } => {
                let mut hdr = Header::new(
                    py,
                    &self.names,
                    source,
                    HeaderConfig {
                        endian,
                        offset,
                        fake_exif: fake,
                        strict: opts.strict,
                        detailed: opts.details,
                        truncate_tags: opts.truncate_tags,
                        builtin_types: opts.builtin_types,
                    },
                );

                let mut thumb_ifd: i64 = 0;
                let ifds = hdr.list_ifd(py)?;
                for (ctr, ifd) in ifds.into_iter().enumerate() {
                    let ifd_name = match ctr {
                        0 => Cow::Borrowed("Image"),
                        1 => {
                            thumb_ifd = ifd;
                            Cow::Borrowed("Thumbnail")
                        }
                        _ => Cow::Owned(format!("IFD {ctr}")),
                    };
                    hdr.dump_ifd(
                        py,
                        DumpIfdArgs {
                            ifd,
                            ifd_name: &ifd_name,
                            tag_dict: None,
                            relative: false,
                            stop_tag: opts.stop_tag.as_deref(),
                            depth: 0,
                        },
                    )?;
                }

                hdr.process_exif_and_subifds(py, opts.stop_tag.as_deref())?;

                if opts.details
                    && hdr.tracked.maker_note.is_some()
                    && hdr.tracked.image_make.is_some()
                {
                    makernote::decode_maker_note(&mut hdr, py)?;
                }

                if thumb_ifd != 0 && opts.extract_thumbnail {
                    hdr.extract_tiff_thumbnail()?;
                    hdr.extract_jpeg_thumbnail(py)?;
                }

                let (tags, warnings) = hdr.finish(py)?;
                Ok((Some(tags), warnings))
            }
        }
    }
}

fn resolve_start_pos(
    py: Python<'_>,
    fh: &Bound<'_, PyAny>,
    auto_seek: &Bound<'_, PyAny>,
) -> Result<i64> {
    if auto_seek.is_truthy()? {
        return Ok(0);
    }
    let pos_obj = fh.call_method0(intern!(py, "tell"))?;
    Ok(pos_obj.extract::<i64>()?)
}

fn parse_options(
    stop_tag: &Bound<'_, PyAny>,
    details: &Bound<'_, PyAny>,
    strict: &Bound<'_, PyAny>,
    truncate_tags: &Bound<'_, PyAny>,
    extract_thumbnail: &Bound<'_, PyAny>,
    builtin_types: &Bound<'_, PyAny>,
) -> Result<ReadOptions> {
    let stop_tag = if stop_tag.is_none() {
        None
    } else {
        let s = stop_tag
            .cast_exact::<PyString>()
            .map_err(|_| Stop::Declined)?;
        Some(s.to_cow()?.into_owned())
    };
    Ok(ReadOptions {
        stop_tag,
        details: details.is_truthy()?,
        strict: strict.is_truthy()?,
        truncate_tags: truncate_tags.is_truthy()?,
        extract_thumbnail: extract_thumbnail.is_truthy()?,
        builtin_types: builtin_types.is_truthy()?,
    })
}

fn rewind_best_effort(py: Python<'_>, fh: &Bound<'_, PyAny>, start_pos: i64) {
    let _ = fh.call_method1(intern!(py, "seek"), (start_pos,));
}

/// Native extension module for oxiport-exifread.
#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Reader>()?;
    m.add_function(wrap_pyfunction!(home::is_home, m)?)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))
}
