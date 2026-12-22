//! Descriptions of numbers by their first digits: places, carriers and time zones.

mod describe;
mod language;
mod source;
mod table;

pub use describe::{
    carrier_name, country_name, description, description_of_valid, time_zones,
    time_zones_of_geographical,
};
pub use language::Language;
pub use source::{carrier_data, geocode_data, locale_data, timezone_data};
