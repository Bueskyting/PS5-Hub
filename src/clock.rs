//! Dates: seconds since 1970 in UTC inside the program, this PC's time for people.
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Days since 1970 of a date (Howard Hinnant's days_from_civil).
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let of_era = year.rem_euclid(400);
    let of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    year.div_euclid(400) * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// "20261231002734", and "2026-12-31T00:27:34Z" as GitHub writes it.
pub fn from_digits(text: &str) -> Option<u64> {
    let digits: String = text.split('.').next()?.chars().filter(char::is_ascii_digit).collect();
    let part = |from: usize, to: usize| digits.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (part(0, 4)?, part(4, 6)?, part(6, 8)?);
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let seconds = part(8, 10)? * 3600 + part(10, 12)? * 60 + part(12, 14)?;
    (days(year, month, day) * 86_400 + seconds).try_into().ok()
}

/// "2026-12-31 02:27" in this PC's time zone.
pub fn local(time: u64) -> String {
    let ticks = time.saturating_add(11_644_473_600).saturating_mul(10_000_000);
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    unsafe {
        let (mut utc, mut here): (SYSTEMTIME, SYSTEMTIME) = (std::mem::zeroed(), std::mem::zeroed());
        if FileTimeToSystemTime(&file, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut here) == 0 {
            return "?".into();
        }
        format!("{:04}-{:02}-{:02} {:02}:{:02}", here.wYear, here.wMonth, here.wDay, here.wHour, here.wMinute)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(from_digits("19700101000000"), Some(0));
        assert_eq!(from_digits("20240229120000"), Some(1_709_208_000));
        assert_eq!(from_digits("2026-12-30T10:44:40Z"), Some(1_798_627_480));
        assert_eq!(from_digits("20261231002734.123"), from_digits("20261231002734"));
        assert!(from_digits("2026").is_none() && from_digits("20261331000000").is_none() && from_digits("").is_none());
        let text = local(1_798_627_480);
        assert!(text.starts_with("2026-12-30 ") && text.ends_with(":44") && text.len() == 16, "{text}");
    }
}
