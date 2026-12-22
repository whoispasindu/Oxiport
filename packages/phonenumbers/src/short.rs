//! Short numbers, such as those of emergency services.

use pyo3::prelude::*;

use crate::metadata::{Desc, Region, State};
use crate::number::Number;
use crate::parse::{digits_only, possible_number};
use crate::stop::{Step, Stop};

/// What a call costs, with the values of `ShortNumberCost`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cost {
    TollFree = 0,
    Standard = 1,
    Premium = 2,
    Unknown = 3,
}

/// The short numbers of the regions that share a number's country code.
pub struct ShortNumbers<'s, 'py> {
    pub py: Python<'py>,
    pub state: &'s State,
}

fn regions<'s>(py: Python<'_>, state: &'s State, number: &Number) -> Step<&'s [String]> {
    let country = state.country(py, number.country)?;
    Ok(country.map_or(&[], |country| &country.regions))
}

fn matches(desc: Option<&Desc>, digits: &[u8]) -> Step<bool> {
    desc.map_or(Ok(false), |desc| desc.matches(digits))
}

fn is_possible(metadata: &Region, digits: &[u8]) -> Step<bool> {
    let lengths = &metadata.general()?.lengths;
    Ok(lengths.contains(&(digits.len() as i64)))
}

impl<'s> ShortNumbers<'s, '_> {
    fn metadata(&self, number: &Number, region: &str) -> Step<Option<&'s Region>> {
        if !regions(self.py, self.state, number)?
            .iter()
            .any(|name| name == region)
        {
            return Ok(None);
        }
        self.state.short_region(self.py, region)
    }

    /// Like `is_possible_short_number_for_region`.
    pub fn is_possible_in(&self, number: &Number, region: &str) -> Step<bool> {
        match self.metadata(number, region)? {
            Some(metadata) => is_possible(metadata, &number.national_significant()),
            None => Ok(false),
        }
    }

    /// Like `is_possible_short_number`.
    pub fn is_possible(&self, number: &Number) -> Step<bool> {
        for region in regions(self.py, self.state, number)? {
            if self.is_possible_in(number, region)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Like `is_valid_short_number_for_region`.
    pub fn is_valid_in(&self, number: &Number, region: &str) -> Step<bool> {
        let Some(metadata) = self.metadata(number, region)? else {
            return Ok(false);
        };
        let digits = number.national_significant();
        if !metadata.general()?.matches(&digits)? {
            return Ok(false);
        }
        let short_code = metadata.short_code.as_ref().ok_or(Stop::Decline)?;
        short_code.matches(&digits)
    }

    /// Like `is_valid_short_number`.
    pub fn is_valid(&self, number: &Number) -> Step<bool> {
        let regions = regions(self.py, self.state, number)?;
        let Some(region) = self.region_of(number, regions)? else {
            return Ok(false);
        };
        Ok(regions.len() > 1 || self.is_valid_in(number, region)?)
    }

    /// Like `_region_code_for_short_number_from_region_list`.
    fn region_of(&self, number: &Number, regions: &'s [String]) -> Step<Option<&'s str>> {
        if let [only] = regions {
            return Ok(Some(only));
        }
        let digits = number.national_significant();
        for region in regions {
            if let Some(metadata) = self.state.short_region(self.py, region)?
                && matches(metadata.short_code.as_ref(), &digits)?
            {
                return Ok(Some(region));
            }
        }
        Ok(None)
    }

    /// Like `expected_cost_for_region`.
    fn cost_of(&self, number: &Number, region: &str) -> Step<Cost> {
        let Some(metadata) = self.metadata(number, region)? else {
            return Ok(Cost::Unknown);
        };
        let digits = number.national_significant();
        if !is_possible(metadata, &digits)? {
            return Ok(Cost::Unknown);
        }
        if matches(metadata.premium_rate.as_ref(), &digits)? {
            return Ok(Cost::Premium);
        }
        if matches(metadata.standard_rate.as_ref(), &digits)? {
            return Ok(Cost::Standard);
        }
        let is_emergency = match &metadata.emergency {
            Some(emergency) => emergency.matches_pattern(&digits, false)?,
            None => false,
        };
        let is_free = matches(metadata.toll_free.as_ref(), &digits)? || is_emergency;
        Ok(if is_free {
            Cost::TollFree
        } else {
            Cost::Unknown
        })
    }

    /// Like `expected_cost`.
    fn worst_cost(&self, number: &Number) -> Step<Cost> {
        let regions = regions(self.py, self.state, number)?;
        if regions.is_empty() {
            return Ok(Cost::Unknown);
        }
        let mut cost = Cost::TollFree;
        for region in regions {
            match self.cost_of(number, region)? {
                Cost::TollFree => {}
                Cost::Standard => cost = Cost::Standard,
                worst => return Ok(worst),
            }
        }
        Ok(cost)
    }

    /// Like `_matches_emergency_number_helper`.
    pub fn is_emergency(&self, text: &[char], region: &str, start_is_enough: bool) -> Step<bool> {
        let number = possible_number(text);
        if number.first().copied().is_some_and(crate::chars::is_plus) {
            return Ok(false);
        }
        let metadata = self.state.short_region(self.py, &region.to_uppercase())?;
        let Some(emergency) = metadata.and_then(|metadata| metadata.emergency.as_ref()) else {
            return Ok(false);
        };
        let start_is_enough = start_is_enough && !matches!(region, "BR" | "CL" | "NI");
        emergency.matches_pattern(&digits_only(number), start_is_enough)
    }

    /// Like `is_carrier_specific`.
    pub fn is_carrier_specific(&self, number: &Number) -> Step<bool> {
        let regions = regions(self.py, self.state, number)?;
        match self.region_of(number, regions)? {
            Some(region) => self.is_carrier_specific_in(number, region),
            None => Ok(false),
        }
    }

    /// Like `is_carrier_specific_for_region`.
    pub fn is_carrier_specific_in(&self, number: &Number, region: &str) -> Step<bool> {
        let metadata = self.metadata(number, region)?;
        let desc = metadata.and_then(|metadata| metadata.carrier_specific.as_ref());
        matches(desc, &number.national_significant())
    }

    /// Like `is_sms_service_for_region`.
    pub fn is_sms_service_in(&self, number: &Number, region: &str) -> Step<bool> {
        let metadata = self.metadata(number, region)?;
        let desc = metadata.and_then(|metadata| metadata.sms_services.as_ref());
        matches(desc, &number.national_significant())
    }

    /// Like `expected_cost_for_region`, as a value of `ShortNumberCost`.
    pub fn cost_in(&self, number: &Number, region: &str) -> Step<i32> {
        Ok(self.cost_of(number, region)? as i32)
    }

    /// Like `expected_cost`, as a value of `ShortNumberCost`.
    pub fn cost(&self, number: &Number) -> Step<i32> {
        Ok(self.worst_cost(number)? as i32)
    }
}
