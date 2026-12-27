//! Excel serial date conversion matching `openpyxl.utils.datetime.from_excel`.

/// Days from 1970-01-01 to 1899-12-30 (`WINDOWS_EPOCH`).
const WINDOWS_EPOCH_DAYS: i64 = -25_569;
/// Days from 1970-01-01 to 1904-01-01 (`MAC_EPOCH`).
const MAC_EPOCH_DAYS: i64 = -24_107;
/// Upper bound of Excel serial dates handled in Rust (`9999-12-31` + 1).
const MAX_SERIAL: f64 = 2_958_466.0;
/// Milliseconds in a standard 24-hour day.
const MS_PER_DAY: u32 = 86_400_000;
/// Days between 0000-03-01 and 1970-01-01 for civil calendar conversion.
const CIVIL_SHIFT: i64 = 719_468;
/// Days in a 400-year Gregorian cycle.
const DAYS_PER_ERA: i64 = 146_097;

/// Recognised workbook date epochs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpochKind {
    Windows,
    Mac,
    Other,
}

/// Calendar date-time or time-of-day produced from an Excel serial value.
#[derive(Clone, Copy, Debug)]
pub enum ExcelDate {
    DateTime(i32, u32, u32, u32, u32, u32, u32),
    Time(u32, u32, u32, u32),
}

/// Converts an Excel serial number in `[0, 2958466)` for a known epoch.
pub fn from_excel_fast(value: f64, epoch: EpochKind) -> Option<ExcelDate> {
    if !(0.0..MAX_SERIAL).contains(&value) {
        return None;
    }
    let epoch_days = match epoch {
        EpochKind::Windows => WINDOWS_EPOCH_DAYS,
        EpochKind::Mac => MAC_EPOCH_DAYS,
        EpochKind::Other => return None,
    };

    let day = value.floor();
    let fraction = value - day;
    let ms = ((fraction * 86_400.0) * 1000.0).round_ties_even() as u32;
    let diff_days = ms / MS_PER_DAY;
    let rem_ms = ms % MS_PER_DAY;
    let total_secs = rem_ms / 1000;
    let microsecond = (rem_ms % 1000) * 1000;
    let hour = total_secs / 3600;
    let minute = (total_secs % 3600) / 60;
    let second = total_secs % 60;

    if value < 1.0 && diff_days == 0 {
        return Some(ExcelDate::Time(hour, minute, second, microsecond));
    }

    let mut days = (day as i64).checked_add(i64::from(diff_days))?;
    if value > 0.0 && value < 60.0 && epoch == EpochKind::Windows {
        days = days.checked_add(1)?;
    }

    let unix_days = epoch_days.checked_add(days)?;
    let (year, month, mday) = civil_from_days(unix_days);
    if !(1..=9999).contains(&year) {
        return None;
    }
    Some(ExcelDate::DateTime(
        year,
        month,
        mday,
        hour,
        minute,
        second,
        microsecond,
    ))
}

fn civil_from_days(days_since_unix: i64) -> (i32, u32, u32) {
    let z = days_since_unix + CIVIL_SHIFT;
    let era = z.div_euclid(DAYS_PER_ERA);
    let doe = z.rem_euclid(DAYS_PER_ERA) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    (year as i32, month as u32, day as u32)
}
