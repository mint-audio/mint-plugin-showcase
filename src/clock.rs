//! The time where the server is. Only this file reads it.

use crate::garden::Moment;
use chrono::{DateTime, Datelike, Local, TimeZone, Timelike};

#[derive(Clone, Debug, Default)]
pub struct Clock {
    /// A file with the time in it, for tests.
    #[cfg(debug_assertions)]
    set: Option<std::path::PathBuf>,
}

impl Clock {
    pub fn new() -> Self {
        Self {
            #[cfg(debug_assertions)]
            set: std::env::var_os("SHOWCASE_NOW").map(Into::into),
        }
    }

    pub fn ms(&self) -> i64 {
        #[cfg(debug_assertions)]
        if let Some(set) = self.set.as_ref().and_then(|file| std::fs::read_to_string(file).ok()).and_then(|text| text.trim().parse().ok()) {
            return set;
        }
        crate::mint::unix_ms()
    }

    pub fn now(&self) -> Moment {
        moment(self.ms())
    }
}

fn local(ms: i64) -> DateTime<Local> {
    Local.timestamp_millis_opt(ms).single().unwrap_or_default()
}

pub fn moment(ms: i64) -> Moment {
    let time = local(ms);
    Moment { ms, day: time.num_days_from_ce().into(), minute: time.hour() * 60 + time.minute(), weekday: time.weekday().num_days_from_monday() }
}

/// As people say it: `14:05`, `Yesterday`, `Monday`, `8 Dec`.
pub fn words(ms: i64, now: Moment) -> String {
    let time = local(ms);
    let form = match now.day - moment(ms).day {
        ..=0 => "%H:%M",
        1 => return "Yesterday".into(),
        2..=6 => "%A",
        _ => "%-d %b",
    };
    time.format(form).to_string()
}

/// A day as `8 December`.
pub fn date(ms: i64) -> String {
    local(ms).format("%-d %B").to_string()
}

/// The day so many days before now: a short name for a chart, and a longer one.
pub fn before(now: Moment, days: i64) -> (String, String) {
    let time = local(now.ms) - chrono::Duration::days(days);
    (time.format("%-d").to_string(), time.format("%A, %-d %B").to_string())
}

pub fn hour(minute: u32) -> String {
    format!("{:02}:{:02}", minute / 60 % 24, minute % 60)
}

/// `07:30` as minutes of the day.
pub fn minutes(text: &str) -> Option<u32> {
    let (hours, minutes) = text.split_once(':')?;
    let (hours, minutes): (u32, u32) = (hours.parse().ok()?, minutes.parse().ok()?);
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}
