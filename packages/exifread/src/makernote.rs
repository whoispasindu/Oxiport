use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyString, PyTuple};
use pyo3::{IntoPyObjectExt, intern};

use crate::header::{DumpIfdArgs, Header, TrackedMakerNoteTag, TrackedPrintable};
use crate::source::{Result, Stop};
use crate::values::FieldType;

const NIKON_TYPE1_PREFIX: [i64; 7] = [78, 105, 107, 111, 110, 0, 1];
const NIKON_TYPE2_PREFIX: [i64; 7] = [78, 105, 107, 111, 110, 0, 2];
const APPLE_PREFIX: [i64; 10] = [65, 112, 112, 108, 101, 32, 105, 79, 83, 0];

/// Decode camera-specific MakerNote tags in the original manufacturer order.
pub fn decode_maker_note<'py>(hdr: &mut Header<'_, 'py>, py: Python<'py>) -> Result<()> {
    let Some(note) = hdr.tracked.maker_note.clone() else {
        return Ok(());
    };
    let Some(make_tracked) = hdr.tracked.image_make.clone() else {
        return Ok(());
    };
    let TrackedPrintable::Str(make) = make_tracked else {
        return Err(Stop::Declined);
    };
    let note_offset = note.field_offset;

    if make.contains("NIKON") {
        if note.slice_eq(0, &NIKON_TYPE1_PREFIX) {
            let ifd = note_offset.checked_add(8).ok_or(Stop::Declined)?;
            let table = hdr.names.nikon_old.bind(py);
            dump_makernote(hdr, py, ifd, table, false)?;
        } else if note.slice_eq(0, &NIKON_TYPE2_PREFIX) {
            if !note.slice_eq(12, &[0, 42]) && !note.slice_eq(12, &[42, 0]) {
                return if hdr.strict {
                    Err(Stop::Declined)
                } else {
                    Ok(())
                };
            }
            let ifd = note_offset.checked_add(18).ok_or(Stop::Declined)?;
            let table = hdr.names.nikon_new.bind(py);
            dump_makernote(hdr, py, ifd, table, true)?;
        } else {
            let table = hdr.names.nikon_new.bind(py);
            dump_makernote(hdr, py, note_offset, table, false)?;
        }
        return Ok(());
    }

    if make.starts_with("OLYMPUS") {
        let ifd = note_offset.checked_add(8).ok_or(Stop::Declined)?;
        let table = hdr.names.olympus.bind(py);
        dump_makernote(hdr, py, ifd, table, false)?;
    }

    if make.contains("CASIO") || make.contains("Casio") {
        let table = hdr.names.casio.bind(py);
        dump_makernote(hdr, py, note_offset, table, false)?;
        return Ok(());
    }

    if make.contains("SONY") {
        let table = hdr.names.sony.bind(py);
        dump_makernote(hdr, py, note_offset, table, false)?;
        return Ok(());
    }

    if make == "FUJIFILM" {
        let orig_le = hdr.little_endian;
        let orig_offset = hdr.offset;
        hdr.little_endian = true;
        hdr.offset = orig_offset.checked_add(note_offset).ok_or(Stop::Declined)?;
        let table = hdr.names.fujifilm.bind(py);
        let res = dump_makernote(hdr, py, 12, table, false);
        hdr.little_endian = orig_le;
        hdr.offset = orig_offset;
        return res;
    }

    if make == "Apple" && note.slice_eq(0, &APPLE_PREFIX) {
        let orig_offset = hdr.offset;
        hdr.offset = orig_offset
            .checked_add(note_offset)
            .and_then(|v| v.checked_add(14))
            .ok_or(Stop::Declined)?;
        let table = hdr.names.apple.bind(py);
        let res = dump_makernote(hdr, py, 0, table, false);
        hdr.offset = orig_offset;
        return res;
    }

    if make == "DJI" {
        let orig_le = hdr.little_endian;
        let orig_offset = hdr.offset;
        hdr.little_endian = true;
        hdr.offset = orig_offset.checked_add(note_offset).ok_or(Stop::Declined)?;
        let table = hdr.names.dji.bind(py);
        let res = dump_makernote(hdr, py, 0, table, false);
        hdr.offset = orig_offset;
        hdr.little_endian = orig_le;
        return res;
    }

    if make == "Canon" {
        let table = hdr.names.canon.bind(py);
        dump_makernote(hdr, py, note_offset, table, false)?;
        decode_canon_offset_tags(hdr, py)?;
        decode_canon_camera_info_tag(hdr, py)?;
    }

    Ok(())
}

fn dump_makernote<'py>(
    hdr: &mut Header<'_, 'py>,
    py: Python<'py>,
    ifd: i64,
    table: &Bound<'py, PyAny>,
    relative: bool,
) -> Result<()> {
    hdr.dump_ifd(
        py,
        DumpIfdArgs {
            ifd,
            ifd_name: "MakerNote",
            tag_dict: Some(table),
            relative,
            stop_tag: Some("UNDEF"),
            depth: 0,
        },
    )
}

fn decode_canon_offset_tags<'py>(hdr: &mut Header<'_, 'py>, py: Python<'py>) -> Result<()> {
    let offset_tags = hdr
        .names
        .canon_offset_tags
        .bind(py)
        .cast_exact::<PyDict>()
        .map_err(|_| Stop::Declined)?;

    for (tag_id_obj, tags_dict_obj) in offset_tags.iter() {
        if !tag_id_obj.is_exact_instance_of::<PyInt>() {
            return Err(Stop::Declined);
        }
        let tag_id: i64 = tag_id_obj.extract()?;
        if tag_id < 0 {
            return Err(Stop::Declined);
        }
        let tag_str = format!("MakerNote Tag 0x{tag_id:04X}");
        let Some(tracked_tag) = hdr.tracked.maker_note_tags.remove(&tag_str) else {
            continue;
        };
        let Some(ints) = tracked_tag.ints else {
            return Err(Stop::Declined);
        };
        let mn_tags = tags_dict_obj
            .cast_exact::<PyDict>()
            .map_err(|_| Stop::Declined)?;
        decode_canon_tag(hdr, py, &ints, mn_tags)?;
        hdr.delete_tag(&tag_str)?;
    }

    Ok(())
}

fn decode_canon_tag<'py>(
    hdr: &mut Header<'_, 'py>,
    py: Python<'py>,
    values: &[i64],
    mn_tags: &Bound<'py, PyDict>,
) -> Result<()> {
    let unknown_key = "MakerNote Unknown";
    let mut pending_unknown: Option<i64> = None;

    for (idx_offset, &val) in values.iter().skip(1).enumerate() {
        let tag_idx = idx_offset.checked_add(1).ok_or(Stop::Declined)?;
        if tag_idx & 4095 == 0 {
            py.check_signals()?;
        }
        let Some(entry) = mn_tags.get_item(tag_idx)? else {
            if pending_unknown.is_none() && !hdr.tags.contains(unknown_key)? {
                hdr.tags.set_item(unknown_key, py.None())?;
            }
            pending_unknown = Some(val);
            continue;
        };

        let tuple = entry.cast_exact::<PyTuple>().map_err(|_| Stop::Declined)?;
        if tuple.len() != 2 {
            return Err(Stop::Declined);
        }
        let tag_name_obj = tuple.get_item(0)?;
        let tag_name = tag_name_obj
            .cast_exact::<PyString>()
            .map_err(|_| Stop::Declined)?
            .to_cow()?;
        let tag_format = tuple.get_item(1)?;

        let full_key = format!("MakerNote {tag_name}");
        if full_key == unknown_key {
            pending_unknown = None;
        }

        if tag_format.is_none() {
            let val_str = val.to_string();
            let py_val = val.into_bound_py_any(py)?;
            hdr.insert_canon_str_tag(py, &full_key, &val_str, py_val)?;
        } else if tag_format.is_callable() {
            let py_val = hdr.names.call_own(&tag_format, val)?;
            let printable = py_str_or_reuse(&py_val)?;
            hdr.insert_canon_tag(py, &full_key, printable, py_val)?;
        } else if tag_format.is_exact_instance_of::<PyDict>() {
            let fmt_dict = tag_format
                .cast_exact::<PyDict>()
                .map_err(|_| Stop::Declined)?;
            if let Some(py_val) = fmt_dict.get_item(val)? {
                let printable = py_str_or_reuse(&py_val)?;
                hdr.insert_canon_tag(py, &full_key, printable, py_val)?;
            } else {
                let unknown_py = intern!(py, "Unknown").as_any().clone();
                hdr.insert_canon_str_tag(py, &full_key, "Unknown", unknown_py)?;
            }
        } else {
            return Err(Stop::Declined);
        }
    }

    if let Some(last_val) = pending_unknown {
        let val_str = last_val.to_string();
        let py_val = last_val.into_bound_py_any(py)?;
        hdr.insert_canon_str_tag(py, unknown_key, &val_str, py_val)?;
    }

    Ok(())
}

fn decode_canon_camera_info_tag<'py>(hdr: &mut Header<'_, 'py>, py: Python<'py>) -> Result<()> {
    let key = hdr.names.canon_camera_info_name.clone();
    let Some(info_tag) = hdr.tracked.maker_note_tags.remove(&key) else {
        return Ok(());
    };
    decode_canon_camera_info(hdr, py, &info_tag)?;
    hdr.delete_tag(&key)?;
    Ok(())
}

fn decode_canon_camera_info<'py>(
    hdr: &mut Header<'_, 'py>,
    py: Python<'py>,
    info_tag: &TrackedMakerNoteTag,
) -> Result<()> {
    let Some(model_tracked) = hdr.tracked.image_model.clone() else {
        return Ok(());
    };
    let TrackedPrintable::Str(model) = model_tracked else {
        return Err(Stop::Declined);
    };

    let model_map = hdr
        .names
        .canon_camera_info
        .bind(py)
        .cast_exact::<PyDict>()
        .map_err(|_| Stop::Declined)?;

    let mut matched_tags = None;
    for (pattern, tag_desc) in model_map.iter() {
        let found = hdr
            .names
            .re_search
            .bind(py)
            .call1((&pattern, model.as_str()))?;
        if found.is_truthy()? {
            matched_tags = Some(tag_desc);
            break;
        }
    }
    let Some(camera_info_tags_obj) = matched_tags else {
        return Ok(());
    };

    if !matches!(info_tag.field_type, FieldType::Byte | FieldType::Undefined) {
        return Ok(());
    }
    let Some(ref ints) = info_tag.ints else {
        return Err(Stop::Declined);
    };
    let mut camera_info = Vec::with_capacity(ints.len());
    for &v in ints {
        camera_info.push(u8::try_from(v).map_err(|_| Stop::Declined)?);
    }

    let camera_info_tags = camera_info_tags_obj
        .cast_exact::<PyDict>()
        .map_err(|_| Stop::Declined)?;

    for (offset_obj, tag_obj) in camera_info_tags.iter() {
        if !offset_obj.is_exact_instance_of::<PyInt>() {
            return Err(Stop::Declined);
        }
        let offset_i64: i64 = offset_obj.extract()?;
        let offset = usize::try_from(offset_i64).map_err(|_| Stop::Declined)?;

        let tuple = tag_obj
            .cast_exact::<PyTuple>()
            .map_err(|_| Stop::Declined)?;
        if tuple.len() != 3 {
            return Err(Stop::Declined);
        }
        let tag_name_obj = tuple.get_item(0)?;
        let tag_name = tag_name_obj
            .cast_exact::<PyString>()
            .map_err(|_| Stop::Declined)?
            .to_cow()?;
        let tag_fmt_obj = tuple.get_item(1)?;
        let tag_fmt = tag_fmt_obj
            .cast_exact::<PyString>()
            .map_err(|_| Stop::Declined)?
            .to_cow()?;
        let tag_func = tuple.get_item(2)?;

        let Some(raw_val) = unpack_camera_info_value(&camera_info, offset, &tag_fmt)? else {
            continue;
        };
        let tag_value = hdr.names.call_own(&tag_func, raw_val)?;
        let printable = py_str_or_reuse(&tag_value)?;
        let full_key = format!("MakerNote {tag_name}");
        hdr.insert_canon_tag(py, &full_key, printable, tag_value)?;
    }

    Ok(())
}

fn unpack_camera_info_value(data: &[u8], offset: usize, fmt: &str) -> Result<Option<u32>> {
    match fmt {
        "<B" => {
            let Some(end) = offset.checked_add(1) else {
                return Ok(None);
            };
            let Some(slice) = data.get(offset..end) else {
                return Ok(None);
            };
            let arr = <[u8; 1]>::try_from(slice).map_err(|_| Stop::Declined)?;
            Ok(Some(u32::from(u8::from_le_bytes(arr))))
        }
        "<H" => {
            let Some(end) = offset.checked_add(2) else {
                return Ok(None);
            };
            let Some(slice) = data.get(offset..end) else {
                return Ok(None);
            };
            let arr = <[u8; 2]>::try_from(slice).map_err(|_| Stop::Declined)?;
            Ok(Some(u32::from(u16::from_le_bytes(arr))))
        }
        "<L" => {
            let Some(end) = offset.checked_add(4) else {
                return Ok(None);
            };
            let Some(slice) = data.get(offset..end) else {
                return Ok(None);
            };
            let arr = <[u8; 4]>::try_from(slice).map_err(|_| Stop::Declined)?;
            Ok(Some(u32::from_le_bytes(arr)))
        }
        _ => Err(Stop::Declined),
    }
}

fn py_str_or_reuse<'py>(val: &Bound<'py, PyAny>) -> Result<Bound<'py, PyAny>> {
    if val.is_exact_instance_of::<PyString>() {
        Ok(val.clone())
    } else {
        Ok(val.str()?.into_any())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unpack_camera_info_value() {
        let data = [0x12, 0x34, 0x56, 0x78, 0x9A];
        assert_eq!(
            unpack_camera_info_value(&data, 0, "<B").ok(),
            Some(Some(0x12))
        );
        assert_eq!(
            unpack_camera_info_value(&data, 1, "<H").ok(),
            Some(Some(0x5634))
        );
        assert_eq!(
            unpack_camera_info_value(&data, 1, "<L").ok(),
            Some(Some(0x9A78_5634))
        );
        assert_eq!(unpack_camera_info_value(&data, 3, "<L").ok(), Some(None));
        assert!(unpack_camera_info_value(&data, 0, ">H").is_err());
    }
}
