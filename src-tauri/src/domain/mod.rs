//! Provider-independent Chronos domain types and rules live here.
 //! Keep Tauri, React, database drivers, and provider SDKs out of this module.

#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, NaiveTime, TimeZone};
    use chrono_tz::Europe::Berlin;
    use chrono_tz::Pacific::Apia;

    #[test]
    fn daylight_saving_spring_gap_is_not_a_valid_local_time() {
        let local = NaiveDate::from_ymd_opt(2024, 3, 31).unwrap()
            .and_time(NaiveTime::from_hms_opt(2, 30, 0).unwrap());
        assert!(Berlin.from_local_datetime(&local).single().is_none());
    }

    #[test]
    fn daylight_saving_fall_overlap_has_two_distinct_instants() {
        let local = NaiveDate::from_ymd_opt(2024, 10, 27).unwrap()
            .and_time(NaiveTime::from_hms_opt(2, 30, 0).unwrap());
        assert!(Berlin.from_local_datetime(&local).earliest().is_some());
        assert!(Berlin.from_local_datetime(&local).latest().is_some());
        assert_ne!(Berlin.from_local_datetime(&local).earliest(), Berlin.from_local_datetime(&local).latest());
    }

    #[test]
    fn date_line_skip_is_represented_as_a_missing_local_date() {
        let skipped = NaiveDate::from_ymd_opt(2011, 12, 30).unwrap()
            .and_time(NaiveTime::from_hms_opt(12, 0, 0).unwrap());
        assert!(Apia.from_local_datetime(&skipped).single().is_none());
    }
}
