//! Resolution of parsed cell children into typed plain-Rust cell values.

use super::date::{EpochKind, ExcelDate, from_excel_fast};
use super::row::RowConfig;
use super::value::{Num, parse_number, parse_u32_9};
use super::xml::{ScanErr, TextRef};

/// Upper limit of timedelta serial values guaranteed not to overflow `datetime.timedelta`.
const MAX_TIMEDELTA_DAYS: f64 = 999_999_999.0;

/// Cell data type codes matching openpyxl.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataType {
    N,
    S,
    B,
    Str,
    D,
    E,
    InlineStr,
    F,
}

/// Resolved cell value stored in plain Rust before Python object construction.
#[derive(Clone, Copy, Debug)]
pub enum CellVal {
    None,
    Int(i64),
    Float(f64),
    Bool(bool),
    SharedStr(usize),
    Text(TextRef),
    IsoDate(TextRef),
    ExcelDate(ExcelDate),
    ExcelDateFallback {
        num: Num,
        is_timedelta: bool,
    },
    SimpleFormula(TextRef),
    ComplexFormula {
        text: TextRef,
        attr_start: usize,
        attr_len: usize,
    },
}

/// Raw formula child collected while parsing `<c>`.
#[derive(Clone, Copy, Debug)]
pub struct RawFormula {
    pub text: TextRef,
    pub attr_start: usize,
    pub attr_len: usize,
    pub simple: bool,
}

/// Children discovered inside one `<c>` element.
#[derive(Clone, Copy, Debug, Default)]
pub struct CellChildren {
    pub has_v: bool,
    pub v_text: Option<TextRef>,
    pub formula: Option<RawFormula>,
    pub has_is: bool,
    pub is_text: TextRef,
}

/// Resolves the final `(DataType, CellVal)` for a cell following `WorkSheetParser.parse_cell`.
pub fn resolve_cell_value(
    bytes: &[u8],
    arena: &str,
    cfg: &RowConfig<'_>,
    data_type: DataType,
    style_id: u32,
    children: &CellChildren,
) -> Result<(DataType, CellVal), ScanErr> {
    if !cfg.data_only
        && let Some(f) = children.formula
    {
        let val = if f.simple {
            CellVal::SimpleFormula(f.text)
        } else {
            CellVal::ComplexFormula {
                text: f.text,
                attr_start: f.attr_start,
                attr_len: f.attr_len,
            }
        };
        return Ok((DataType::F, val));
    }
    if data_type != DataType::InlineStr
        && let Some(vt) = children.v_text
    {
        let vt_bytes = vt.resolve_bytes(bytes, arena).ok_or(ScanErr::Decline)?;
        return resolve_v_value(cfg, data_type, style_id, vt, vt_bytes);
    }
    if data_type == DataType::InlineStr && children.has_is {
        return Ok((DataType::S, CellVal::Text(children.is_text)));
    }
    Ok((data_type, CellVal::None))
}

fn resolve_v_value(
    cfg: &RowConfig<'_>,
    data_type: DataType,
    style_id: u32,
    vt: TextRef,
    vt_bytes: &[u8],
) -> Result<(DataType, CellVal), ScanErr> {
    match data_type {
        DataType::N => resolve_numeric(cfg, style_id, vt_bytes),
        DataType::S => {
            let idx = parse_u32_9(vt_bytes).ok_or(ScanErr::Decline)? as usize;
            if idx >= cfg.shared_strings_len {
                return Err(ScanErr::Decline);
            }
            Ok((DataType::S, CellVal::SharedStr(idx)))
        }
        DataType::B => match vt_bytes {
            b"0" => Ok((DataType::B, CellVal::Bool(false))),
            b"1" => Ok((DataType::B, CellVal::Bool(true))),
            _ => Err(ScanErr::Decline),
        },
        DataType::Str => Ok((DataType::S, CellVal::Text(vt))),
        DataType::E => Ok((DataType::E, CellVal::Text(vt))),
        DataType::D => Ok((DataType::D, CellVal::IsoDate(vt))),
        DataType::InlineStr | DataType::F => Err(ScanErr::Decline),
    }
}

fn resolve_numeric(
    cfg: &RowConfig<'_>,
    style_id: u32,
    vt_bytes: &[u8],
) -> Result<(DataType, CellVal), ScanErr> {
    let num = parse_number(vt_bytes).ok_or(ScanErr::Decline)?;
    if cfg.date_formats.contains(&style_id) {
        let is_td = cfg.timedelta_formats.contains(&style_id);
        if is_td || cfg.epoch == EpochKind::Other {
            let f = num.as_f64();
            if !f.is_finite() || (is_td && f.abs() >= MAX_TIMEDELTA_DAYS) {
                return Err(ScanErr::Decline);
            }
            return Ok((
                DataType::D,
                CellVal::ExcelDateFallback {
                    num,
                    is_timedelta: is_td,
                },
            ));
        }
        let dt = from_excel_fast(num.as_f64(), cfg.epoch).ok_or(ScanErr::Decline)?;
        return Ok((DataType::D, CellVal::ExcelDate(dt)));
    }
    let val = match num {
        Num::Int(i) => CellVal::Int(i),
        Num::Float(f) => CellVal::Float(f),
    };
    Ok((DataType::N, val))
}
