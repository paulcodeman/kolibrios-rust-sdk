use crate::io;
use crate::sys::time::{SystemTime, UNIX_EPOCH};
use crate::sys::unsupported;
use crate::time::Duration;

const SECONDS_PER_DAY: u64 = 86_400;
const fn leap_year(year: u16) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}
fn month_len(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + u8::from(leap_year(year)),
        _ => 0,
    }
}
fn days_before_year(year: u16) -> u64 {
    fn leap_days_through(year: u64) -> u64 {
        year / 4 - year / 100 + year / 400
    }
    365 * u64::from(year - 1970) + leap_days_through(u64::from(year - 1))
        - leap_days_through(1969)
}

pub(crate) fn decode_time(record: [u8; 8]) -> io::Result<SystemTime> {
    // KolibriOS metadata supplies a calendar date with no timezone. Interpret
    // it as UTC, consistently with the KolibriOS Go port. A missing date is
    // distinct from a real timestamp at midnight.
    let [sec, min, hour, _, day, month, year_lo, year_hi] = record;
    let year = u16::from_le_bytes([year_lo, year_hi]);
    if record[4..] == [0; 4] || year < 1970 {
        return unsupported();
    }
    let elapsed = gregorian_duration(year, month, day, hour, min, sec)
        .ok_or(io::ErrorKind::InvalidData)?;
    UNIX_EPOCH.checked_add_duration(&elapsed).ok_or(io::ErrorKind::InvalidData.into())
}

pub(crate) fn gregorian_duration(
    year: u16, month: u8, day: u8, hour: u8, min: u8, sec: u8,
) -> Option<Duration> {
    if year < 1970 || day == 0 || day > month_len(year, month) || hour > 23 || min > 59 || sec > 59 {
        return None;
    }
    let days = days_before_year(year) + (1..month).map(|m| u64::from(month_len(year, m))).sum::<u64>()
        + u64::from(day - 1);
    let elapsed = days * SECONDS_PER_DAY
        + u64::from(hour) * 3600 + u64::from(min) * 60 + u64::from(sec);
    Some(Duration::from_secs(elapsed))
}

pub(crate) fn encode_set_time(time: SystemTime) -> io::Result<[u8; 8]> {
    let elapsed = time.sub_time(&UNIX_EPOCH).map_err(|_| io::ErrorKind::InvalidInput)?.as_secs();
    let elapsed_days = elapsed / SECONDS_PER_DAY;
    // Bound writes to the representable range of stock FAT even when another
    // filesystem might support more. The driver applies its own granularity.
    if !(days_before_year(1980)..days_before_year(2108)).contains(&elapsed_days) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut year = 1980;
    while elapsed_days >= days_before_year(year + 1) {
        year += 1;
    }
    let mut day = (elapsed_days - days_before_year(year)) as u16;
    let mut month = 1;
    while day >= u16::from(month_len(year, month)) {
        day -= u16::from(month_len(year, month));
        month += 1;
    }
    let mut result = [0; 8];
    let seconds = elapsed % SECONDS_PER_DAY;
    result[0] = (seconds % 60) as u8;
    result[1] = ((seconds / 60) % 60) as u8;
    result[2] = (seconds / 3600) as u8;
    result[4] = day as u8 + 1;
    result[5] = month;
    result[6..8].copy_from_slice(&year.to_le_bytes());
    Ok(result)
}
