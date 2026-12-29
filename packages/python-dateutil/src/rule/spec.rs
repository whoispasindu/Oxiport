//! Rule specification data structures matching `rrule.py`.

/// Recurrence frequency constants matching `rrule.py`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Freq {
    Yearly = 0,
    Monthly = 1,
    Weekly = 2,
    Daily = 3,
    Hourly = 4,
    Minutely = 5,
    Secondly = 6,
}

impl Freq {
    /// Converts a Python frequency integer `0..=6` to `Freq`.
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Yearly),
            1 => Some(Self::Monthly),
            2 => Some(Self::Weekly),
            3 => Some(Self::Daily),
            4 => Some(Self::Hourly),
            5 => Some(Self::Minutely),
            6 => Some(Self::Secondly),
            _ => None,
        }
    }
}

/// Comparable wall-clock key for fast `dtstart` and same-tz `until` checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DtKey {
    pub ord: i32,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub microsecond: u32,
}

/// How to compare generated occurrences against `rrule._until`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UntilSpec {
    None,
    SameTz(DtKey),
    OtherTz,
}

/// Pure extracted specification of an `rrule` instance.
#[derive(Debug)]
pub struct RuleSpec {
    pub freq: Freq,
    pub interval: i32,
    pub wkst: i32,
    pub dtstart: DtKey,
    pub count: Option<i64>,
    pub until: UntilSpec,
    pub bymonth: Vec<i32>,
    pub byweekno: Vec<i32>,
    pub byyearday: Vec<i32>,
    pub byweekday: Vec<i32>,
    pub bynweekday: Vec<(i32, i32)>,
    pub byeaster: Vec<i32>,
    pub bymonthday: Vec<i32>,
    pub bynmonthday: Vec<i32>,
    pub bysetpos: Vec<i32>,
    pub byhour: Option<Vec<u8>>,
    pub byminute: Option<Vec<u8>>,
    pub bysecond: Option<Vec<u8>>,
    pub base_timeset: Vec<(u8, u8, u8)>,
}
