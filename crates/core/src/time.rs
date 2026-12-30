use crate::{Error, Result};
use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};

/// The shop's calendar day at a moment in time.
pub fn day_of(ms: i64, zone: &str) -> Result<Date> {
    let zone = TimeZone::get(zone).map_err(|_| Error::about("time_zone", zone))?;
    let at = Timestamp::from_millisecond(ms).map_err(|e| Error::about("time", e))?;
    Ok(at.to_zoned_datetime(zone).date())
}

/// "2026-12-30 0905 07": sorts by time and is a valid file name everywhere.
pub fn stamp(ms: i64, zone: &str) -> Result<String> {
    let zone = TimeZone::get(zone).map_err(|_| Error::about("time_zone", zone))?;
    let at = Timestamp::from_millisecond(ms).map_err(|e| Error::about("time", e))?;
    Ok(at.to_zoned_datetime(zone).strftime("%Y-%m-%d %H%M %S").to_string())
}

/// First and last moment (exclusive) of a shop day.
pub fn day_bounds(day: Date, zone: &str) -> Result<(i64, i64)> {
    let zone = TimeZone::get(zone).map_err(|_| Error::about("time_zone", zone))?;
    let start = |d: Date| {
        d.to_zoned_datetime(zone.clone()).map(|z| z.timestamp().as_millisecond()).map_err(|e| Error::about("time", e))
    };
    Ok((start(day)?, start(day + 1.day())?))
}

/// Accepts '06/2028' or '2028-06' and returns '2028-06'.
pub fn parse_month(text: &str) -> Result<String> {
    let text = text.trim();
    let bad = || Error::about("bad_expiry", text);
    let (year, month) = match (text.split_once('/'), text.split_once('-')) {
        (Some((m, y)), _) => (y, m),
        (_, Some((y, m))) => (y, m),
        _ => return Err(bad()),
    };
    let (year, month): (u16, u8) = (year.parse().map_err(|_| bad())?, month.parse().map_err(|_| bad())?);
    if !(2000..=2099).contains(&year) || !(1..=12).contains(&month) {
        return Err(bad());
    }
    Ok(format!("{year}-{month:02}"))
}

/// Whole months from `today` until the month a batch expires in. Negative means expired.
pub fn months_left(expires: &str, today: Date) -> Option<i32> {
    let (y, m) = expires.split_once('-')?;
    let (y, m): (i32, i32) = (y.parse().ok()?, m.parse().ok()?);
    Some((y - i32::from(today.year())) * 12 + m - i32::from(today.month()))
}

pub fn expired(expires: &str, today: Date) -> bool {
    months_left(expires, today).is_some_and(|m| m < 0)
}
