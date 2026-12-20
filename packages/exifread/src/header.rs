use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use pyo3::exceptions::{PyKeyError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};
use pyo3::{IntoPyObjectExt, intern};

use crate::source::{Result, Source, Stop};
use crate::text;
use crate::values::{self, FieldType, Printable, Values};

const MAX_IFD_DEPTH: usize = 10;
const MAX_MAKERNOTE_COUNT: i64 = 10_000_000;
const MAX_WARNINGS: usize = 10_000;
const MAX_SUB_IFDS: usize = 1_000;

/// Live Python object references passed into `Reader(names)`.
pub struct Names {
    /// `object.__new__` builtin method.
    pub object_new: Py<PyAny>,
    /// `IfdTag` class.
    pub ifd_tag: Py<PyAny>,
    /// `Ratio` class.
    pub ratio: Py<PyAny>,
    field_types: [Py<PyAny>; 14],
    /// Live `EXIF_TAGS` dict.
    pub exif_tags: Py<PyAny>,
    /// Live `IGNORE_TAGS` container.
    pub ignore_tags: Py<PyAny>,
    /// `make_string` function reference.
    pub make_string: Py<PyAny>,
    /// `make_string_uc` function reference.
    pub make_string_uc: Py<PyAny>,
    /// Live `nikon.TAGS_OLD` dict.
    pub nikon_old: Py<PyAny>,
    /// Live `nikon.TAGS_NEW` dict.
    pub nikon_new: Py<PyAny>,
    /// Live `olympus.TAGS` dict.
    pub olympus: Py<PyAny>,
    /// Live `casio.TAGS` dict.
    pub casio: Py<PyAny>,
    /// Live `sony.TAGS` dict.
    pub sony: Py<PyAny>,
    /// Live `fujifilm.TAGS` dict.
    pub fujifilm: Py<PyAny>,
    /// Live `apple.TAGS` dict.
    pub apple: Py<PyAny>,
    /// Live `dji.TAGS` dict.
    pub dji: Py<PyAny>,
    /// Live `canon.TAGS` dict.
    pub canon: Py<PyAny>,
    /// Live `canon.OFFSET_TAGS` dict.
    pub canon_offset_tags: Py<PyAny>,
    /// Live `canon.CAMERA_INFO_MODEL_MAP` dict.
    pub canon_camera_info: Py<PyAny>,
    /// `canon.CAMERA_INFO_TAG_NAME` string.
    pub canon_camera_info_name: String,
    /// `re.search` function reference.
    pub re_search: Py<PyAny>,
    own_functions: Vec<Py<PyAny>>,
    own_addresses: HashSet<usize>,
}

impl Names {
    /// Extract all required references from the `names` Python dict.
    pub fn from_dict(py: Python<'_>, dict: &Bound<'_, PyDict>) -> PyResult<Self> {
        let builtins = py.import("builtins")?;
        let object_new = builtins
            .getattr(intern!(py, "object"))?
            .getattr(intern!(py, "__new__"))?
            .unbind();

        let ft_obj = get_required(dict, "field_types")?;
        let ft_tuple = ft_obj
            .cast::<PyTuple>()
            .map_err(|_| PyValueError::new_err("field_types must be a tuple of length 14"))?;
        if ft_tuple.len() != 14 {
            return Err(PyValueError::new_err(
                "field_types must be a tuple of length 14",
            ));
        }
        let mut ft_vec = Vec::with_capacity(14);
        for idx in 0..14 {
            ft_vec.push(ft_tuple.get_item(idx)?.unbind());
        }
        let field_types: [Py<PyAny>; 14] = ft_vec
            .try_into()
            .map_err(|_| PyValueError::new_err("field_types must have 14 elements"))?;

        let camera_info_name_obj = get_required(dict, "canon_camera_info_name")?;
        let canon_camera_info_name = camera_info_name_obj
            .cast_exact::<PyString>()
            .map_err(|_| PyValueError::new_err("canon_camera_info_name must be a str"))?
            .to_cow()?
            .into_owned();

        let own_functions: Vec<Py<PyAny>> = get_required(dict, "own_functions")?.extract()?;
        let own_addresses = own_functions
            .iter()
            .map(|function| function.as_ptr() as usize)
            .collect();

        Ok(Self {
            object_new,
            ifd_tag: get_required(dict, "IfdTag")?.unbind(),
            ratio: get_required(dict, "Ratio")?.unbind(),
            field_types,
            exif_tags: get_required(dict, "EXIF_TAGS")?.unbind(),
            ignore_tags: get_required(dict, "IGNORE_TAGS")?.unbind(),
            make_string: get_required(dict, "make_string")?.unbind(),
            make_string_uc: get_required(dict, "make_string_uc")?.unbind(),
            nikon_old: get_required(dict, "nikon_old")?.unbind(),
            nikon_new: get_required(dict, "nikon_new")?.unbind(),
            olympus: get_required(dict, "olympus")?.unbind(),
            casio: get_required(dict, "casio")?.unbind(),
            sony: get_required(dict, "sony")?.unbind(),
            fujifilm: get_required(dict, "fujifilm")?.unbind(),
            apple: get_required(dict, "apple")?.unbind(),
            dji: get_required(dict, "dji")?.unbind(),
            canon: get_required(dict, "canon")?.unbind(),
            canon_offset_tags: get_required(dict, "canon_offset_tags")?.unbind(),
            canon_camera_info: get_required(dict, "canon_camera_info")?.unbind(),
            canon_camera_info_name,
            re_search: get_required(dict, "re_search")?.unbind(),
            own_functions,
            own_addresses,
        })
    }

    /// Call a function from a tag table, declining any that a user added.
    ///
    /// A user's function may have side effects, so it must not run again in the fallback.
    pub fn call_own<'py>(
        &self,
        function: &Bound<'py, PyAny>,
        argument: impl IntoPyObject<'py>,
    ) -> Result<Bound<'py, PyAny>> {
        debug_assert_eq!(self.own_functions.len(), self.own_addresses.len());
        if !self.own_addresses.contains(&(function.as_ptr() as usize)) {
            return Err(Stop::Declined);
        }
        Ok(function.call1((argument,))?)
    }

    /// Return the Python `FieldType` enum member for `ft`.
    pub fn field_type<'py>(&self, py: Python<'py>, ft: FieldType) -> Result<&Bound<'py, PyAny>> {
        self.field_types
            .get(ft.index())
            .map(|item| item.bind(py))
            .ok_or(Stop::Declined)
    }
}

fn get_required<'py>(dict: &Bound<'py, PyDict>, key: &str) -> PyResult<Bound<'py, PyAny>> {
    dict.get_item(key)?
        .ok_or_else(|| PyKeyError::new_err(key.to_owned()))
}

/// Warning record to be emitted via Python's `logger.warning`.
pub enum Warning {
    /// Missing EXIF sentinel warning.
    Missing(String),
    /// Short read in `s2n`.
    UnexpectedSliceLength(usize),
    /// Loop detected in IFD chain.
    IfdLoop,
    /// Failed float unpack.
    CorruptedField(String),
    /// Failed UTF-8 decode in an ASCII field.
    CorruptedAsciiField(String, String),
    /// Sub-IFD tag has empty values.
    NoSubIfdValues(String),
    /// IFD offset is not an integer.
    CorruptedIfd(String),
}

impl Warning {
    /// Convert this warning into a `(format, *args)` Python tuple.
    pub fn to_py_tuple<'py>(&self, py: Python<'py>) -> Result<Bound<'py, PyTuple>> {
        match self {
            Self::Missing(text) => Ok(PyTuple::new(
                py,
                [
                    PyString::new(py, "<missing>").into_any(),
                    PyString::new(py, text).into_any(),
                ],
            )?),
            Self::UnexpectedSliceLength(n) => Ok(PyTuple::new(
                py,
                [
                    PyString::new(py, "Unexpected slice length: %d").into_any(),
                    (*n).into_bound_py_any(py)?,
                ],
            )?),
            Self::IfdLoop => Ok(PyTuple::new(
                py,
                [PyString::new(py, "IFD loop detected.").into_any()],
            )?),
            Self::CorruptedField(tag_name) => Ok(PyTuple::new(
                py,
                [
                    PyString::new(py, "Possibly corrupted field %s").into_any(),
                    PyString::new(py, tag_name).into_any(),
                ],
            )?),
            Self::CorruptedAsciiField(tag_name, ifd_name) => Ok(PyTuple::new(
                py,
                [
                    PyString::new(py, "Possibly corrupted field %s in %s IFD").into_any(),
                    PyString::new(py, tag_name).into_any(),
                    PyString::new(py, ifd_name).into_any(),
                ],
            )?),
            Self::NoSubIfdValues(name) => Ok(PyTuple::new(
                py,
                [
                    PyString::new(py, "No values found for %s SubIFD").into_any(),
                    PyString::new(py, name).into_any(),
                ],
            )?),
            Self::CorruptedIfd(name) => Ok(PyTuple::new(
                py,
                [
                    PyString::new(py, "Possibly corrupted IFD: %s").into_any(),
                    PyString::new(py, name).into_any(),
                ],
            )?),
        }
    }
}

/// First element classification for tags whose `values[0]` is inspected later.
#[derive(Debug, Clone, Copy)]
pub enum FirstValue {
    /// Empty sequence.
    Empty,
    /// Integer first value.
    Int(i64),
    /// Non-integer first value.
    NonInt,
    /// Ratio with a zero denominator, which raises when used as an offset.
    ZeroDenominator,
}

impl FirstValue {
    fn from_values(values: &Values) -> Self {
        match values {
            Values::Ints(v) => v.first().copied().map_or(Self::Empty, Self::Int),
            Values::Bytes(b) => b
                .first()
                .copied()
                .map_or(Self::Empty, |byte| Self::Int(i64::from(byte))),
            Values::Ratios(v) => match v.first() {
                None => Self::Empty,
                Some((_, 0)) => Self::ZeroDenominator,
                Some(_) => Self::NonInt,
            },
            Values::Floats(v) => {
                if v.is_empty() {
                    Self::Empty
                } else {
                    Self::NonInt
                }
            }
            Values::Text(s) => {
                if s.is_empty() {
                    Self::Empty
                } else {
                    Self::NonInt
                }
            }
        }
    }
}

/// Element classification for `Image SubIFDs`.
#[derive(Debug, Clone, Copy)]
pub enum SubIfdOffset {
    /// Integer IFD offset.
    Int(i64),
    /// Non-integer offset entry.
    NonInt,
}

fn sub_ifd_offsets_from_values(values: &Values) -> Vec<SubIfdOffset> {
    match values {
        Values::Ints(v) => v.iter().copied().map(SubIfdOffset::Int).collect(),
        Values::Bytes(b) => b
            .iter()
            .copied()
            .map(|byte| SubIfdOffset::Int(i64::from(byte)))
            .collect(),
        Values::Ratios(v) => vec![SubIfdOffset::NonInt; v.len()],
        Values::Floats(v) => vec![SubIfdOffset::NonInt; v.len()],
        Values::Text(s) => vec![SubIfdOffset::NonInt; s.chars().count()],
    }
}

/// Tracked printable string for tags inspected by MakerNote decoding.
#[derive(Debug, Clone)]
pub enum TrackedPrintable {
    /// Native string value.
    Str(String),
    /// Non-string object returned by a custom callable.
    NonStr,
}

impl TrackedPrintable {
    fn from_printable(printable: &Printable<'_>) -> Self {
        match printable {
            Printable::Str(s) => Self::Str(s.clone()),
            Printable::Py(obj) => match obj.cast_exact::<PyString>() {
                Ok(s) => match s.to_cow() {
                    Ok(cow) => Self::Str(cow.into_owned()),
                    Err(_) => Self::NonStr,
                },
                Err(_) => Self::NonStr,
            },
        }
    }
}

/// Tracked metadata for `EXIF MakerNote`.
#[derive(Debug, Clone)]
pub struct TrackedMakerNote {
    /// Byte offset of the MakerNote field relative to the EXIF header.
    pub field_offset: i64,
    prefix: Option<Vec<Option<i64>>>,
}

impl TrackedMakerNote {
    fn from_tag(field_offset: i64, values: &Values) -> Self {
        let prefix = match values {
            Values::Ints(v) => Some(v.iter().take(14).copied().map(Some).collect()),
            Values::Ratios(v) => Some(
                v.iter()
                    .take(14)
                    .map(|&(n, d)| (d == 1).then_some(n))
                    .collect(),
            ),
            Values::Floats(_) | Values::Text(_) | Values::Bytes(_) => None,
        };
        Self {
            field_offset,
            prefix,
        }
    }

    /// Compare `note.values[start..start + expected.len()]` against an integer slice.
    pub fn slice_eq(&self, start: usize, expected: &[i64]) -> bool {
        let Some(ref prefix) = self.prefix else {
            return false;
        };
        let end = start.saturating_add(expected.len());
        let Some(slice) = prefix.get(start..end) else {
            return false;
        };
        slice
            .iter()
            .zip(expected)
            .all(|(&got, &exp)| got == Some(exp))
    }
}

/// Tracked metadata for `MakerNote JPEGThumbnail`.
#[derive(Debug, Clone, Copy)]
pub enum TrackedMakerNoteThumb {
    /// Normal IFD tag with first offset value and byte length.
    Tag {
        /// First element of `values`.
        first: FirstValue,
        /// Tag byte length (`count * type_length`).
        field_length: i64,
    },
    /// Overwritten with a non-standard value that must decline if read.
    Decline,
}

/// Tracked metadata for `MakerNote Tag 0x...` entries used by Canon decoding.
#[derive(Debug, Clone)]
pub struct TrackedMakerNoteTag {
    /// Original field type.
    pub field_type: FieldType,
    /// Native integer values, if the tag stored integers.
    pub ints: Option<Vec<i64>>,
}

/// Native copies of only the tags needed by later EXIF processing steps.
#[derive(Default)]
pub struct TrackedTags {
    /// `Image ExifOffset`.
    pub image_exif_offset: Option<FirstValue>,
    /// `Image SubIFDs`.
    pub image_sub_ifds: Option<Vec<SubIfdOffset>>,
    /// `Image Make`.
    pub image_make: Option<TrackedPrintable>,
    /// `Image Model`.
    pub image_model: Option<TrackedPrintable>,
    /// `EXIF MakerNote`.
    pub maker_note: Option<TrackedMakerNote>,
    /// Whether `Thumbnail Compression` printable equals `"Uncompressed TIFF"`.
    pub thumbnail_compression_is_uncompressed: bool,
    /// `Thumbnail JPEGInterchangeFormat`.
    pub thumb_jpeg_offset: Option<FirstValue>,
    /// `Thumbnail JPEGInterchangeFormatLength`.
    pub thumb_jpeg_length: Option<FirstValue>,
    /// `MakerNote JPEGThumbnail`.
    pub maker_note_jpeg_thumbnail: Option<TrackedMakerNoteThumb>,
    /// `MakerNote Tag 0x...` and `canon.CAMERA_INFO_TAG_NAME`.
    pub maker_note_tags: HashMap<String, TrackedMakerNoteTag>,
}

struct TagMeta {
    field_type: FieldType,
    field_offset: i64,
    field_length: i64,
}

impl TrackedTags {
    fn record_ifd_tag(
        &mut self,
        key: &str,
        meta: TagMeta,
        values: &Values,
        printable: &Printable<'_>,
        camera_info_name: &str,
    ) -> Result<()> {
        match key {
            "Image ExifOffset" => {
                self.image_exif_offset = Some(FirstValue::from_values(values));
            }
            "Image SubIFDs" => {
                let zero_ratio = matches!(values, Values::Ratios(v) if v.iter().any(|r| r.1 == 0));
                if values.len() > MAX_SUB_IFDS || zero_ratio {
                    return Err(Stop::Declined);
                }
                self.image_sub_ifds = Some(sub_ifd_offsets_from_values(values));
            }
            "Image Make" => {
                self.image_make = Some(TrackedPrintable::from_printable(printable));
            }
            "Image Model" => {
                self.image_model = Some(TrackedPrintable::from_printable(printable));
            }
            "EXIF MakerNote" => {
                self.maker_note = Some(TrackedMakerNote::from_tag(meta.field_offset, values));
            }
            "Thumbnail Compression" => {
                self.thumbnail_compression_is_uncompressed =
                    printable.eq_str("Uncompressed TIFF")?;
            }
            "Thumbnail JPEGInterchangeFormat" => {
                self.thumb_jpeg_offset = Some(FirstValue::from_values(values));
            }
            "Thumbnail JPEGInterchangeFormatLength" => {
                self.thumb_jpeg_length = Some(FirstValue::from_values(values));
            }
            "MakerNote JPEGThumbnail" => {
                self.maker_note_jpeg_thumbnail = Some(TrackedMakerNoteThumb::Tag {
                    first: FirstValue::from_values(values),
                    field_length: meta.field_length,
                });
            }
            _ => {}
        }
        let other_make =
            matches!(&self.image_make, Some(TrackedPrintable::Str(make)) if make != "Canon");
        if !other_make && (key.starts_with("MakerNote Tag 0x") || key == camera_info_name) {
            let ints = match values {
                Values::Ints(v) => Some(v.clone()),
                Values::Bytes(b) => Some(b.iter().copied().map(i64::from).collect()),
                _ => None,
            };
            self.maker_note_tags.insert(
                key.to_owned(),
                TrackedMakerNoteTag {
                    field_type: meta.field_type,
                    ints,
                },
            );
        }
        Ok(())
    }

    fn record_canon_tag(&mut self, key: &str, camera_info_name: &str) {
        if key == "MakerNote JPEGThumbnail" {
            self.maker_note_jpeg_thumbnail = Some(TrackedMakerNoteThumb::Decline);
        }
        if key.starts_with("MakerNote Tag 0x") || key == camera_info_name {
            self.maker_note_tags.insert(
                key.to_owned(),
                TrackedMakerNoteTag {
                    field_type: FieldType::Proprietary,
                    ints: None,
                },
            );
        }
    }

    fn remove(&mut self, key: &str, camera_info_name: &str) {
        match key {
            "Image ExifOffset" => self.image_exif_offset = None,
            "Image SubIFDs" => self.image_sub_ifds = None,
            "Image Make" => self.image_make = None,
            "Image Model" => self.image_model = None,
            "EXIF MakerNote" => self.maker_note = None,
            "Thumbnail Compression" => self.thumbnail_compression_is_uncompressed = false,
            "Thumbnail JPEGInterchangeFormat" => self.thumb_jpeg_offset = None,
            "Thumbnail JPEGInterchangeFormatLength" => self.thumb_jpeg_length = None,
            "MakerNote JPEGThumbnail" => self.maker_note_jpeg_thumbnail = None,
            _ => {}
        }
        if key.starts_with("MakerNote Tag 0x") || key == camera_info_name {
            self.maker_note_tags.remove(key);
        }
    }
}

/// Configuration for initializing an EXIF `Header`.
pub struct HeaderConfig {
    /// EXIF header endianness byte (`b'I'` for little-endian).
    pub endian: u8,
    /// Base EXIF header offset in the file.
    pub offset: i64,
    /// Whether this header uses a synthetic JPEG EXIF offset.
    pub fake_exif: bool,
    /// Strict error mode.
    pub strict: bool,
    /// Whether to parse detailed tags and MakerNotes.
    pub detailed: bool,
    /// Whether to truncate long printable values.
    pub truncate_tags: bool,
    /// Whether to store converted Python builtin types directly.
    pub builtin_types: bool,
}

/// Fields used to construct a Python `IfdTag` object.
pub struct IfdTagFields<'py> {
    /// Printable representation.
    pub printable: Bound<'py, PyAny>,
    /// Numeric tag ID.
    pub tag: i64,
    /// TIFF field type.
    pub field_type: FieldType,
    /// Tag values Python object.
    pub values: Bound<'py, PyAny>,
    /// Field offset relative to the EXIF header.
    pub field_offset: i64,
    /// Field byte length.
    pub field_length: i64,
    /// Whether serialization prefers `printable`.
    pub prefer_printable: bool,
}

/// Parameters for a `dump_ifd` invocation.
pub struct DumpIfdArgs<'a, 'py> {
    /// IFD offset relative to the EXIF header.
    pub ifd: i64,
    /// Prefix name for tags in this IFD.
    pub ifd_name: &'a str,
    /// Optional tag dictionary override (defaults to `EXIF_TAGS`).
    pub tag_dict: Option<&'a Bound<'py, PyAny>>,
    /// Whether offsets are Nikon-style relative offsets.
    pub relative: bool,
    /// Optional stop tag name.
    pub stop_tag: Option<&'a str>,
    /// Current Sub-IFD recursion depth.
    pub depth: usize,
}

struct TagEntry<'py> {
    name: String,
    second: Option<Bound<'py, PyAny>>,
}

/// EXIF header parser mirroring `exifread.core.exif_header.ExifHeader`.
pub struct Header<'a, 'py> {
    /// Shared live Python references.
    pub names: &'a Names,
    /// Buffered binary file cursor.
    pub source: Source<'py>,
    /// `true` for Intel little-endian (`b'I'`), `false` otherwise.
    pub little_endian: bool,
    /// Base EXIF offset in the file.
    pub offset: i64,
    /// Whether fake EXIF offset adjustment applies.
    pub fake_exif: bool,
    /// Strict mode flag.
    pub strict: bool,
    /// Detailed mode flag.
    pub detailed: bool,
    /// Truncate printable tags flag.
    pub truncate_tags: bool,
    /// Store builtin converted values directly.
    pub builtin_types: bool,
    /// Output tags Python dictionary.
    pub tags: Bound<'py, PyDict>,
    /// Native tracked copies of tags needed by later phases.
    pub tracked: TrackedTags,
    warnings: Vec<Warning>,
    signal_counter: u32,
}

impl<'a, 'py> Header<'a, 'py> {
    /// Create a new EXIF header parser.
    pub fn new(
        py: Python<'py>,
        names: &'a Names,
        source: Source<'py>,
        config: HeaderConfig,
    ) -> Self {
        Self {
            names,
            source,
            little_endian: config.endian == b'I',
            offset: config.offset,
            fake_exif: config.fake_exif,
            strict: config.strict,
            detailed: config.detailed,
            truncate_tags: config.truncate_tags,
            builtin_types: config.builtin_types,
            tags: PyDict::new(py),
            tracked: TrackedTags::default(),
            warnings: Vec::new(),
            signal_counter: 0,
        }
    }

    /// Record a warning to be logged by the Python shim.
    pub fn push_warning(&mut self, warning: Warning) {
        self.warnings.push(warning);
    }

    /// Read a 1-, 2-, or 4-byte integer at `self.offset + offset`.
    pub fn s2n(&mut self, offset: i64, length: usize, signed: bool) -> Result<i64> {
        let pos = self.offset.checked_add(offset).ok_or(Stop::Declined)?;
        self.source.seek(pos)?;
        match length {
            1 => {
                let (buf, n) = self.source.read_array::<1>()?;
                if n == 0 {
                    return Ok(0);
                }
                if signed {
                    Ok(i64::from(i8::from_ne_bytes(buf)))
                } else {
                    Ok(i64::from(u8::from_ne_bytes(buf)))
                }
            }
            2 => {
                let (buf, n) = self.source.read_array::<2>()?;
                if n == 0 {
                    return Ok(0);
                }
                if n != 2 {
                    self.push_warning(Warning::UnexpectedSliceLength(n));
                    return Ok(0);
                }
                Ok(values::decode_i16_or_u16(buf, signed, self.little_endian))
            }
            4 => {
                let (buf, n) = self.source.read_array::<4>()?;
                if n == 0 {
                    return Ok(0);
                }
                if n != 4 {
                    self.push_warning(Warning::UnexpectedSliceLength(n));
                    return Ok(0);
                }
                Ok(values::decode_i32_or_u32(buf, signed, self.little_endian))
            }
            _ => Err(Stop::Declined),
        }
    }

    fn first_ifd(&mut self) -> Result<i64> {
        self.s2n(4, 4, false)
    }

    fn next_ifd(&mut self, ifd: i64) -> Result<i64> {
        let entries = self.s2n(ifd, 2, false)?;
        let table_bytes = entries.checked_mul(12).ok_or(Stop::Declined)?;
        let next_pos = ifd
            .checked_add(2)
            .and_then(|v| v.checked_add(table_bytes))
            .ok_or(Stop::Declined)?;
        let next_ifd = self.s2n(next_pos, 4, false)?;
        if next_ifd == ifd { Ok(0) } else { Ok(next_ifd) }
    }

    /// Return the list of top-level IFD offsets in the header.
    pub fn list_ifd(&mut self, py: Python<'py>) -> Result<Vec<i64>> {
        let mut current = self.first_ifd()?;
        let mut ifds = Vec::new();
        let mut seen = HashSet::new();
        let mut steps: u32 = 0;

        while current != 0 {
            steps = steps.wrapping_add(1);
            if steps & 255 == 0 {
                py.check_signals()?;
            }
            if !seen.insert(current) {
                self.push_warning(Warning::IfdLoop);
                break;
            }
            ifds.push(current);
            current = self.next_ifd(current)?;
        }

        Ok(ifds)
    }

    fn tick_signals(&mut self, py: Python<'py>) -> Result<()> {
        self.signal_counter = self.signal_counter.wrapping_add(1);
        if self.signal_counter & 255 == 0 {
            py.check_signals()?;
        }
        if self.warnings.len() > MAX_WARNINGS {
            return Err(Stop::Declined);
        }
        Ok(())
    }

    /// Parse all entries of an IFD and insert their tags into `self.tags`.
    pub fn dump_ifd(&mut self, py: Python<'py>, args: DumpIfdArgs<'_, 'py>) -> Result<()> {
        if args.depth > MAX_IFD_DEPTH {
            return Err(Stop::Declined);
        }
        let table_any = match args.tag_dict {
            Some(dict) => dict,
            None => self.names.exif_tags.bind(py),
        };
        let tag_dict = table_any
            .cast_exact::<PyDict>()
            .map_err(|_| Stop::Declined)?;

        let entries = self.s2n(args.ifd, 2, false)?;
        for idx in 0..entries {
            self.tick_signals(py)?;
            let step = idx.checked_mul(12).ok_or(Stop::Declined)?;
            let entry = args
                .ifd
                .checked_add(2)
                .and_then(|v| v.checked_add(step))
                .ok_or(Stop::Declined)?;
            let tag = self.s2n(entry, 2, false)?;

            let parsed_entry = lookup_tag_entry(tag_dict, tag)?;
            let tag_name = match &parsed_entry {
                Some(entry_info) => Cow::Borrowed(entry_info.name.as_str()),
                None => Cow::Owned(format!("Tag 0x{tag:04X}")),
            };

            let ignored = !self.detailed && self.names.ignore_tags.bind(py).contains(tag)?;
            if !ignored {
                self.process_tag(py, &args, parsed_entry.as_ref(), entry, tag, &tag_name)?;
            }

            if args.stop_tag == Some(tag_name.as_ref()) {
                break;
            }
        }
        Ok(())
    }

    fn process_tag(
        &mut self,
        py: Python<'py>,
        args: &DumpIfdArgs<'_, 'py>,
        tag_entry: Option<&TagEntry<'py>>,
        entry: i64,
        tag: i64,
        tag_name: &str,
    ) -> Result<()> {
        let type_pos = entry.checked_add(2).ok_or(Stop::Declined)?;
        let field_type_id = self.s2n(type_pos, 2, false)?;
        let Some(field_type) = FieldType::from_id(field_type_id) else {
            return if self.strict {
                Err(Stop::Declined)
            } else {
                Ok(())
            };
        };
        if field_type == FieldType::Proprietary {
            return if self.strict {
                Err(Stop::Declined)
            } else {
                Ok(())
            };
        }

        let type_length = field_type.type_length();
        let count_pos = entry.checked_add(4).ok_or(Stop::Declined)?;
        let count = self.s2n(count_pos, 4, false)?;
        let mut offset = entry.checked_add(8).ok_or(Stop::Declined)?;
        let field_length = count.checked_mul(type_length).ok_or(Stop::Declined)?;

        if field_length > 4 {
            if args.relative {
                let tmp_offset = self.s2n(offset, 4, false)?;
                offset = tmp_offset
                    .checked_add(args.ifd)
                    .and_then(|v| v.checked_sub(8))
                    .ok_or(Stop::Declined)?;
                if self.fake_exif {
                    offset = offset.checked_add(18).ok_or(Stop::Declined)?;
                }
            } else {
                offset = self.s2n(offset, 4, false)?;
            }
        }

        let field_offset = offset;
        let values = if field_type == FieldType::Ascii {
            self.process_ascii_field(args.ifd_name, tag_name, count, offset)?
        } else {
            self.process_field(tag_name, count, field_type, type_length, offset)?
        };

        let second = tag_entry.and_then(|e| e.second.as_ref());
        let (printable, prefer_printable, cached_py_values) =
            self.compute_printable(py, args, count, &values, field_type, second)?;

        let full_key = format!("{} {tag_name}", args.ifd_name);
        self.tracked.record_ifd_tag(
            &full_key,
            TagMeta {
                field_type,
                field_offset,
                field_length,
            },
            &values,
            &printable,
            &self.names.canon_camera_info_name,
        )?;

        let dict_val = if self.builtin_types {
            values::convert_to_builtin(
                py,
                &full_key,
                field_type,
                &values,
                &printable,
                prefer_printable,
            )?
        } else {
            let py_values = match cached_py_values {
                Some(v) => v,
                None => values::values_to_py(py, self.names, &values)?,
            };
            self.build_ifd_tag(
                py,
                IfdTagFields {
                    printable: printable.into_py(py),
                    tag,
                    field_type,
                    values: py_values,
                    field_offset,
                    field_length,
                    prefer_printable,
                },
            )?
        };

        self.tags.set_item(full_key.as_str(), dict_val)?;
        Ok(())
    }

    fn process_ascii_field(
        &mut self,
        ifd_name: &str,
        tag_name: &str,
        count: i64,
        offset: i64,
    ) -> Result<Values> {
        if count == 0 {
            return Ok(Values::Text(String::new()));
        }
        if isize::try_from(count).is_err() {
            return Err(Stop::Declined);
        }
        let pos = self.offset.checked_add(offset).ok_or(Stop::Declined)?;
        let count_u64 = u64::try_from(count).map_err(|_| Stop::Declined)?;
        self.source.seek(pos)?;
        let raw = self.source.read_until_nul(count_u64)?;
        match String::from_utf8(raw) {
            Ok(s) => Ok(Values::Text(s)),
            Err(err) => {
                self.push_warning(Warning::CorruptedAsciiField(
                    tag_name.to_owned(),
                    ifd_name.to_owned(),
                ));
                Ok(Values::Bytes(err.into_bytes()))
            }
        }
    }

    fn process_field(
        &mut self,
        tag_name: &str,
        count: i64,
        field_type: FieldType,
        type_length: i64,
        offset: i64,
    ) -> Result<Values> {
        let signed = field_type.is_signed();
        if count >= 1000 {
            if tag_name == "MakerNote" || tag_name == self.names.canon_camera_info_name {
                if count > MAX_MAKERNOTE_COUNT || type_length == 8 {
                    return Err(Stop::Declined);
                }
                let count_usize = usize::try_from(count).map_err(|_| Stop::Declined)?;
                let len_usize = usize::try_from(type_length).map_err(|_| Stop::Declined)?;
                let ints = self.read_ints_bulk(offset, count_usize, len_usize, signed)?;
                return Ok(Values::Ints(ints));
            }
            return Ok(Values::Ints(Vec::new()));
        }

        let count_usize = usize::try_from(count).map_err(|_| Stop::Declined)?;
        if field_type.is_ratio() {
            let mut ratios = Vec::with_capacity(count_usize);
            let mut cur = offset;
            for _ in 0..count_usize {
                let num = self.s2n(cur, 4, signed)?;
                let den_pos = cur.checked_add(4).ok_or(Stop::Declined)?;
                let den = self.s2n(den_pos, 4, signed)?;
                ratios.push(values::reduce_ratio(num, den));
                cur = cur.checked_add(8).ok_or(Stop::Declined)?;
            }
            return Ok(Values::Ratios(ratios));
        }

        if field_type.is_float() {
            let mut floats = Vec::with_capacity(count_usize);
            let mut cur = offset;
            for _ in 0..count_usize {
                let pos = self.offset.checked_add(cur).ok_or(Stop::Declined)?;
                self.source.seek(pos)?;
                if field_type == FieldType::Float32 {
                    let (buf, n) = self.source.read_array::<4>()?;
                    if n == 4 {
                        let f = if self.little_endian {
                            f32::from_le_bytes(buf)
                        } else {
                            f32::from_be_bytes(buf)
                        };
                        floats.push(f64::from(f));
                    } else {
                        self.push_warning(Warning::CorruptedField(tag_name.to_owned()));
                    }
                } else {
                    let (buf, n) = self.source.read_array::<8>()?;
                    if n == 8 {
                        let f = if self.little_endian {
                            f64::from_le_bytes(buf)
                        } else {
                            f64::from_be_bytes(buf)
                        };
                        floats.push(f);
                    } else {
                        self.push_warning(Warning::CorruptedField(tag_name.to_owned()));
                    }
                }
                cur = cur.checked_add(type_length).ok_or(Stop::Declined)?;
            }
            return Ok(Values::Floats(floats));
        }

        let len_usize = usize::try_from(type_length).map_err(|_| Stop::Declined)?;
        let ints = self.read_ints_bulk(offset, count_usize, len_usize, signed)?;
        Ok(Values::Ints(ints))
    }

    fn read_ints_bulk(
        &mut self,
        field_offset: i64,
        count: usize,
        type_length: usize,
        signed: bool,
    ) -> Result<Vec<i64>> {
        if count == 0 {
            return Ok(Vec::new());
        }
        if count == 1 {
            let val = self.s2n(field_offset, type_length, signed)?;
            return Ok(vec![val]);
        }

        let start_pos = self
            .offset
            .checked_add(field_offset)
            .ok_or(Stop::Declined)?;
        let total_bytes = count.checked_mul(type_length).ok_or(Stop::Declined)?;
        let last_off = (count - 1).checked_mul(type_length).ok_or(Stop::Declined)?;
        let last_off_i64 = i64::try_from(last_off).map_err(|_| Stop::Declined)?;
        let last_start = start_pos.checked_add(last_off_i64).ok_or(Stop::Declined)?;

        self.source.seek(start_pos)?;
        let buf = self.source.read(total_bytes)?;
        let read_len_i64 = i64::try_from(buf.len()).map_err(|_| Stop::Declined)?;
        let after_read = start_pos.checked_add(read_len_i64).ok_or(Stop::Declined)?;
        if last_start > after_read {
            self.source.seek(last_start)?;
        }

        let (vals, truncated) =
            values::decode_ints_block(&buf, type_length, signed, self.little_endian, count)?;
        if let Some(rem) = truncated {
            self.push_warning(Warning::UnexpectedSliceLength(rem));
        }
        Ok(vals)
    }

    fn compute_printable(
        &mut self,
        py: Python<'py>,
        args: &DumpIfdArgs<'_, 'py>,
        count: i64,
        values: &Values,
        field_type: FieldType,
        second: Option<&Bound<'py, PyAny>>,
    ) -> Result<(Printable<'py>, bool, Option<Bound<'py, PyAny>>)> {
        if count == 1 && field_type != FieldType::Ascii && values.is_empty() {
            return Err(Stop::Declined);
        }

        let Some(second_obj) = second else {
            let text_val =
                values::default_printable(py, count, values, field_type, self.truncate_tags)?;
            return Ok((Printable::Str(text_val), false, None));
        };

        if second_obj.is_callable() {
            if second_obj.is(self.names.make_string.bind(py))
                && let Values::Ints(ints) = values
            {
                return Ok((Printable::Str(text::make_string(ints)), true, None));
            }
            if second_obj.is(self.names.make_string_uc.bind(py))
                && let Values::Ints(ints) = values
            {
                return Ok((Printable::Str(text::make_string_uc(ints)), true, None));
            }
            let py_values = values::values_to_py(py, self.names, values)?;
            let res = self.names.call_own(second_obj, &py_values)?;
            return Ok((Printable::Py(res), true, Some(py_values)));
        }

        if second_obj.is_instance_of::<PyTuple>() {
            let text_val =
                values::default_printable(py, count, values, field_type, self.truncate_tags)?;
            let tuple = second_obj
                .cast_exact::<PyTuple>()
                .map_err(|_| Stop::Declined)?;
            if tuple.len() != 2 {
                return Err(Stop::Declined);
            }
            let sub_name_obj = tuple.get_item(0)?;
            let sub_name = sub_name_obj
                .cast_exact::<PyString>()
                .map_err(|_| Stop::Declined)?
                .to_cow()?
                .into_owned();
            let sub_table_obj = tuple.get_item(1)?;
            let sub_table = if sub_table_obj.is_none() {
                None
            } else {
                if !sub_table_obj.is_exact_instance_of::<PyDict>() {
                    return Err(Stop::Declined);
                }
                Some(sub_table_obj)
            };

            match FirstValue::from_values(values) {
                FirstValue::ZeroDenominator => return Err(Stop::Declined),
                FirstValue::Empty => {
                    self.push_warning(Warning::NoSubIfdValues(sub_name));
                }
                FirstValue::NonInt => {
                    self.push_warning(Warning::CorruptedIfd(sub_name));
                }
                FirstValue::Int(sub_offset) => {
                    self.dump_ifd(
                        py,
                        DumpIfdArgs {
                            ifd: sub_offset,
                            ifd_name: &sub_name,
                            tag_dict: sub_table.as_ref(),
                            relative: false,
                            stop_tag: args.stop_tag,
                            depth: args.depth.saturating_add(1),
                        },
                    )?;
                }
            }
            return Ok((Printable::Str(text_val), true, None));
        }

        let mapping = second_obj
            .cast_exact::<PyDict>()
            .map_err(|_| Stop::Declined)?;
        let mapped = values::map_printable(py, self.names, mapping, values)?;
        Ok((mapped, true, None))
    }

    /// Process the EXIF IFD and any `Image SubIFDs`.
    pub fn process_exif_and_subifds(
        &mut self,
        py: Python<'py>,
        stop_tag: Option<&str>,
    ) -> Result<()> {
        if let Some(exif_off) = self.tracked.image_exif_offset {
            match exif_off {
                FirstValue::Empty | FirstValue::ZeroDenominator => return Err(Stop::Declined),
                FirstValue::Int(off) => {
                    self.dump_ifd(
                        py,
                        DumpIfdArgs {
                            ifd: off,
                            ifd_name: "EXIF",
                            tag_dict: None,
                            relative: false,
                            stop_tag,
                            depth: 0,
                        },
                    )?;
                }
                FirstValue::NonInt => {
                    self.push_warning(Warning::CorruptedIfd("EXIF".to_owned()));
                }
            }
        }

        if self.detailed
            && let Some(sub_ifds) = self.tracked.image_sub_ifds.take()
        {
            for (subifd_id, item) in sub_ifds.into_iter().enumerate() {
                let ifd_name = format!("EXIF SubIFD{subifd_id}");
                match item {
                    SubIfdOffset::Int(off) => {
                        self.dump_ifd(
                            py,
                            DumpIfdArgs {
                                ifd: off,
                                ifd_name: &ifd_name,
                                tag_dict: None,
                                relative: false,
                                stop_tag,
                                depth: 0,
                            },
                        )?;
                    }
                    SubIfdOffset::NonInt => {
                        self.push_warning(Warning::CorruptedIfd(ifd_name));
                    }
                }
            }
        }

        Ok(())
    }

    /// Decline if an uncompressed TIFF thumbnail must be reconstructed.
    pub fn extract_tiff_thumbnail(&self) -> Result<()> {
        if self.tracked.thumbnail_compression_is_uncompressed {
            return Err(Stop::Declined);
        }
        Ok(())
    }

    /// Extract JPEG thumbnail bytes if present in Thumbnail or MakerNote IFD.
    pub fn extract_jpeg_thumbnail(&mut self, py: Python<'py>) -> Result<()> {
        if let (Some(off), Some(len)) = (
            self.tracked.thumb_jpeg_offset,
            self.tracked.thumb_jpeg_length,
        ) {
            let FirstValue::Int(off_i64) = off else {
                return Err(Stop::Declined);
            };
            let FirstValue::Int(len_i64) = len else {
                return Err(Stop::Declined);
            };
            let size = u64::try_from(len_i64).map_err(|_| Stop::Declined)?;
            let pos = self.offset.checked_add(off_i64).ok_or(Stop::Declined)?;
            self.source.seek(pos)?;
            let data = self.source.read_bytes(size)?;
            self.tags.set_item(intern!(py, "JPEGThumbnail"), data)?;
        }

        if !self.tags.contains(intern!(py, "JPEGThumbnail"))?
            && let Some(mn_thumb) = self.tracked.maker_note_jpeg_thumbnail
        {
            let TrackedMakerNoteThumb::Tag {
                first: FirstValue::Int(off_i64),
                field_length,
            } = mn_thumb
            else {
                return Err(Stop::Declined);
            };
            let size = u64::try_from(field_length).map_err(|_| Stop::Declined)?;
            let pos = self.offset.checked_add(off_i64).ok_or(Stop::Declined)?;
            self.source.seek(pos)?;
            let data = self.source.read_bytes(size)?;
            self.tags.set_item(intern!(py, "JPEGThumbnail"), data)?;
        }

        Ok(())
    }

    /// Construct a Python `IfdTag` using `object.__new__(IfdTag)` and interned attribute names.
    pub fn build_ifd_tag(
        &self,
        py: Python<'py>,
        fields: IfdTagFields<'py>,
    ) -> Result<Bound<'py, PyAny>> {
        let obj = self
            .names
            .object_new
            .bind(py)
            .call1((self.names.ifd_tag.bind(py),))?;
        obj.setattr(intern!(py, "printable"), fields.printable)?;
        obj.setattr(intern!(py, "tag"), fields.tag)?;
        obj.setattr(
            intern!(py, "field_type"),
            self.names.field_type(py, fields.field_type)?,
        )?;
        obj.setattr(intern!(py, "field_offset"), fields.field_offset)?;
        obj.setattr(intern!(py, "field_length"), fields.field_length)?;
        obj.setattr(intern!(py, "values"), fields.values)?;
        obj.setattr(intern!(py, "prefer_printable"), fields.prefer_printable)?;
        Ok(obj)
    }

    /// Insert a synthetic Canon MakerNote tag into `self.tags`.
    pub fn insert_canon_tag(
        &mut self,
        py: Python<'py>,
        full_key: &str,
        printable: Bound<'py, PyAny>,
        values: Bound<'py, PyAny>,
    ) -> Result<()> {
        self.tracked
            .record_canon_tag(full_key, &self.names.canon_camera_info_name);
        let entry_val = if self.builtin_types {
            values::convert_proprietary_py(py, &printable)?
        } else {
            self.build_ifd_tag(
                py,
                IfdTagFields {
                    printable,
                    tag: 0,
                    field_type: FieldType::Proprietary,
                    values,
                    field_offset: 0,
                    field_length: 0,
                    prefer_printable: true,
                },
            )?
        };
        self.tags.set_item(full_key, entry_val)?;
        Ok(())
    }

    /// Insert a synthetic Canon MakerNote tag whose printable is a Rust string.
    pub fn insert_canon_str_tag(
        &mut self,
        py: Python<'py>,
        full_key: &str,
        printable: &str,
        values: Bound<'py, PyAny>,
    ) -> Result<()> {
        self.tracked
            .record_canon_tag(full_key, &self.names.canon_camera_info_name);
        let entry_val = if self.builtin_types {
            values::convert_proprietary_str(py, printable)
        } else {
            self.build_ifd_tag(
                py,
                IfdTagFields {
                    printable: PyString::new(py, printable).into_any(),
                    tag: 0,
                    field_type: FieldType::Proprietary,
                    values,
                    field_offset: 0,
                    field_length: 0,
                    prefer_printable: true,
                },
            )?
        };
        self.tags.set_item(full_key, entry_val)?;
        Ok(())
    }

    /// Delete a key from `self.tags` and drop any tracked native copy.
    pub fn delete_tag(&mut self, key: &str) -> Result<()> {
        self.tags.del_item(key)?;
        self.tracked.remove(key, &self.names.canon_camera_info_name);
        Ok(())
    }

    /// Finalize file position and return `(tags_dict, warnings_list)`.
    pub fn finish(mut self, py: Python<'py>) -> Result<(Bound<'py, PyDict>, Bound<'py, PyList>)> {
        self.source.finish()?;
        let mut warn_items = Vec::with_capacity(self.warnings.len());
        for w in &self.warnings {
            warn_items.push(w.to_py_tuple(py)?.into_any());
        }
        let warnings_list = PyList::new(py, warn_items)?;
        Ok((self.tags, warnings_list))
    }
}

fn lookup_tag_entry<'py>(tag_dict: &Bound<'py, PyDict>, tag: i64) -> Result<Option<TagEntry<'py>>> {
    let Some(entry) = tag_dict.get_item(tag)? else {
        return Ok(None);
    };
    if entry.is_none() {
        return Ok(None);
    }
    let tuple = entry.cast_exact::<PyTuple>().map_err(|_| Stop::Declined)?;
    if tuple.len() != 2 {
        return Err(Stop::Declined);
    }
    let name_obj = tuple.get_item(0)?;
    let name = name_obj
        .cast_exact::<PyString>()
        .map_err(|_| Stop::Declined)?
        .to_cow()?
        .into_owned();
    let second_obj = tuple.get_item(1)?;
    let second = if second_obj.is_none() {
        None
    } else {
        Some(second_obj)
    };
    Ok(Some(TagEntry { name, second }))
}
