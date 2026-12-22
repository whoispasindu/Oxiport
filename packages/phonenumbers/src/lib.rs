//! Rust core of `oxiport-phonenumbers`.

mod api;
mod chars;
mod check;
mod compare;
mod find;
mod format;
mod home;
mod metadata;
mod names;
mod number;
mod parse;
mod regex;
mod short;
mod stop;

use pyo3::prelude::*;

/// The compiled half of `oxiport_phonenumbers`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::api::names::{
        country_name_for_number, description_for_number, description_for_valid_number,
        name_for_number, name_for_valid_number, safe_display_name,
        time_zones_for_geographical_number, time_zones_for_number,
    };
    #[pymodule_export]
    use crate::api::numbers::{
        can_be_internationally_dialled, format_number, format_out_of_country_calling_number,
        is_number_geographical, is_number_match, is_possible_number, is_possible_number_for_type,
        is_possible_number_for_type_with_reason, is_possible_number_with_reason, is_valid_number,
        is_valid_number_for_region, national_significant_number, number_type,
        region_code_for_number,
    };
    #[pymodule_export]
    use crate::api::short::{
        connects_to_emergency_number, expected_cost, expected_cost_for_region, is_carrier_specific,
        is_carrier_specific_for_region, is_emergency_number, is_possible_short_number,
        is_possible_short_number_for_region, is_sms_service_for_region, is_valid_short_number,
        is_valid_short_number_for_region,
    };
    #[pymodule_export]
    use crate::api::text::{
        convert_alpha_characters_in_number, is_alpha_number, is_possible_number_string,
        normalize_diallable_chars_only, normalize_digits_only, parse_number,
    };
    #[pymodule_export]
    use crate::find::Finder;
    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::metadata::forget;
    #[pymodule_export]
    use crate::names::{carrier_data, geocode_data, locale_data, timezone_data};
    #[pymodule_export]
    use crate::stop::use_original;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
