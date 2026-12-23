//! Lengths of time and dates, written and read.

use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveDateTime, TimeZone, Timelike};

/// The names of units and their seconds, longest first. Skript counts 30 days
/// in a month too.
pub const UNITS: &[(&str, f64)] = &[
    ("year", 31_536_000.0),
    ("month", 2_592_000.0),
    ("week", 604_800.0),
    ("day", 86_400.0),
    ("hour", 3600.0),
    ("minute", 60.0),
    ("second", 1.0),
    ("tick", 0.05),
];

/// The seconds in a unit, singular or plural.
pub fn unit(word: &str) -> Option<f64> {
    let word = word.to_lowercase();
    let word = word.strip_suffix('s').unwrap_or(&word);
    UNITS.iter().find(|(u, _)| *u == word).map(|(_, s)| *s)
}

/// Such as `1 hour and 5 minutes`.
pub fn show_span(seconds: f64) -> String {
    if seconds < 0.0 {
        return format!("-{}", show_span(-seconds));
    }
    let mut left = (seconds * 100.0).round() as u64;
    let mut parts = Vec::new();
    // Ticks are shown as parts of a second.
    for (unit, size) in &UNITS[..UNITS.len() - 1] {
        let size = *size as u64 * 100;
        let last = *unit == "second";
        let n = if last {
            left as f64 / 100.0
        } else {
            (left / size) as f64
        };
        if n > 0.0 || (last && parts.is_empty()) {
            parts.push(format!("{n} {unit}{}", if n == 1.0 { "" } else { "s" }));
        }
        left %= size;
    }
    parts.join(" and ")
}

/// Reads `1 hour and 5 minutes`, `90 seconds` or `5m`.
pub fn read_span(text: &str) -> Option<f64> {
    let mut seconds = 0.0;
    let mut rest = text.trim();
    if rest.is_empty() {
        return None;
    }
    while !rest.is_empty() {
        let end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(rest.len());
        let n: f64 = match &rest[..end] {
            // "a minute"
            "" => 1.0,
            n => n.parse().ok()?,
        };
        rest = rest[end..].trim_start();
        let end = rest
            .find(|c: char| !c.is_alphabetic())
            .unwrap_or(rest.len());
        let (mut word, mut after) = rest.split_at(end);
        if word == "a" || word == "an" {
            after = after.trim_start();
            let end = after
                .find(|c: char| !c.is_alphabetic())
                .unwrap_or(after.len());
            (word, after) = after.split_at(end);
        }
        seconds += n * match word.to_lowercase().as_str() {
            "t" => 0.05,
            "s" => 1.0,
            "m" => 60.0,
            "h" => 3600.0,
            "d" => 86_400.0,
            "w" => 604_800.0,
            word => unit(word)?,
        };
        rest = after.trim_start().trim_start_matches(',').trim_start();
        rest = rest.strip_prefix("and ").unwrap_or(rest).trim_start();
    }
    seconds.is_finite().then_some(seconds)
}

/// Milliseconds since 1970.
pub fn now() -> i64 {
    Local::now().timestamp_millis()
}

fn local(date: i64) -> DateTime<Local> {
    match Local.timestamp_millis_opt(date).earliest() {
        Some(date) => date,
        None => DateTime::<Local>::MAX_UTC.into(),
    }
}

pub fn show_date(date: i64) -> String {
    local(date).format("%Y-%m-%d %H:%M:%S").to_string()
}

/// Reads `2026-01-31`, with a time after it if wanted.
pub fn read_date(text: &str) -> Option<i64> {
    let text = text.trim();
    let date = ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M"]
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(text, f).ok())
        .or_else(|| {
            let day = NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()?;
            day.and_hms_opt(0, 0, 0)
        })?;
    Some(
        Local
            .from_local_datetime(&date)
            .earliest()?
            .timestamp_millis(),
    )
}

/// Fills in year, month, day, hour, minute, second and millisecond.
pub fn date(parts: [f64; 7]) -> Option<i64> {
    let whole = |i: usize| -> Option<u32> {
        let n = parts[i].floor();
        (0.0..1e6).contains(&n).then_some(n as u32)
    };
    let year = i32::try_from(whole(0)?).ok()?;
    let day = NaiveDate::from_ymd_opt(year, whole(1)?, whole(2)?)?;
    let date = day.and_hms_milli_opt(whole(3)?, whole(4)?, whole(5)?, whole(6)?)?;
    Some(
        Local
            .from_local_datetime(&date)
            .earliest()?
            .timestamp_millis(),
    )
}

/// Writes a date the way Skript does: `yyyy-MM-dd HH:mm`.
pub fn format_date(date: i64, format: &str) -> Result<String, String> {
    let date = local(date);
    let mut out = String::new();
    let mut rest = format;
    while let Some(c) = rest.chars().next() {
        if c == '\'' {
            let end = rest[1..].find('\'').ok_or("a ' is missing its partner")?;
            out.push_str(if end == 0 { "'" } else { &rest[1..=end] });
            rest = &rest[end + 2..];
            continue;
        }
        let used = rest.find(|o| o != c).unwrap_or(rest.len());
        let n = used / c.len_utf8();
        rest = &rest[used..];
        let number = |n: u32, width: usize| format!("{n:0width$}");
        out.push_str(&match c {
            'y' if n == 2 => number(date.year().rem_euclid(100) as u32, 2),
            'y' => date.year().to_string(),
            'M' if n > 3 => date.format("%B").to_string(),
            'M' if n == 3 => date.format("%b").to_string(),
            'M' => number(date.month(), n),
            'd' => number(date.day(), n),
            'H' => number(date.hour(), n),
            'h' => number(date.hour12().1, n),
            'm' => number(date.minute(), n),
            's' => number(date.second(), n),
            'S' => number(date.timestamp_subsec_millis(), n),
            'a' => date.format("%p").to_string(),
            'E' if n > 3 => date.format("%A").to_string(),
            'E' => date.format("%a").to_string(),
            'z' | 'Z' | 'X' => date.format("%:z").to_string(),
            c if c.is_ascii_alphabetic() => {
                return Err(format!(
                    "{c} means nothing in a date. Put words between ' signs"
                ));
            }
            c => c.to_string().repeat(n),
        });
        if out.len() > 1000 {
            return Err("this way to write a date is too long".into());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_are_written_and_read() {
        for (seconds, text) in [
            (0.0, "0 seconds"),
            (0.25, "0.25 seconds"),
            (1.0, "1 second"),
            (90.0, "1 minute and 30 seconds"),
            (3600.0, "1 hour"),
            (90_061.5, "1 day and 1 hour and 1 minute and 1.5 seconds"),
        ] {
            assert_eq!(show_span(seconds), text);
            assert_eq!(read_span(text), Some(seconds));
        }
        assert_eq!(read_span("1h 5m, 3 ticks"), Some(3900.15));
        assert_eq!(read_span("a minute"), Some(60.0));
        assert_eq!(show_span(-5.0), "-5 seconds");
        for wrong in ["", "5", "minutes ago", "x", "5 apples", "5..5 seconds"] {
            assert_eq!(read_span(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn dates_are_written_and_read() {
        let at = date([2026.0, 3.0, 5.0, 14.0, 7.0, 9.0, 0.0]).unwrap();
        assert_eq!(show_date(at), "2026-03-05 14:07:09");
        assert_eq!(read_date("2026-03-05 14:07:09"), Some(at));
        for (format, expected) in [
            ("yyyy-MM-dd HH:mm:ss", "2026-03-05 14:07:09"),
            ("d/M/yy h:mm a", "5/3/26 2:07 PM"),
            ("EEEE d MMMM 'at' HH''", "Thursday 5 March at 14'"),
        ] {
            assert_eq!(format_date(at, format).unwrap(), expected);
        }
        assert!(format_date(at, "Q").is_err());
        assert!(date([2026.0, 13.0, 1.0, 0.0, 0.0, 0.0, 0.0]).is_none());
        assert!(read_date("tomorrow").is_none());
        format_date(i64::MAX, "yyyy-MM-dd").unwrap();
        show_date(i64::MIN);
    }
}
