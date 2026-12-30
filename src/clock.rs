use std::time::Duration;

use chrono::{NaiveTime, Timelike};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    Twelve,
    TwentyFour,
    Metric,
}

pub struct Reading {
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub period: Option<&'static str>,
    /// Hour, minute and second hands in clockwise turns from the top.
    pub hands: [f32; 3],
}

fn nanos_since_midnight(time: NaiveTime) -> u64 {
    // Chrono can encode a leap second with nanoseconds beyond 999,999,999.
    u64::from(time.num_seconds_from_midnight()) * 1_000_000_000
        + u64::from(time.nanosecond().min(999_999_999))
}

impl Format {
    // A metric day contains 100,000 seconds, each 864 ms long.
    fn units(self) -> (u64, u32) {
        match self {
            Self::Metric => (864_000_000, 100),
            _ => (1_000_000_000, 60),
        }
    }

    pub fn read(self, time: NaiveTime) -> Reading {
        let (tick, base) = self.units();
        let elapsed = nanos_since_midnight(time);
        let ticks = (elapsed / tick) as u32;
        let hour = ticks / base / base;
        let minute = ticks / base % base;
        let second = ticks % base;
        let fraction = (elapsed % tick) as f32 / tick as f32;
        let second_turn = (second as f32 + fraction) / base as f32;
        let minute_turn = (minute as f32 + second_turn) / base as f32;
        let hour_turn = match self {
            Self::Twelve => ((hour % 12) as f32 + minute_turn) / 12.0,
            Self::TwentyFour => (((hour + 12) % 24) as f32 + minute_turn) / 24.0,
            Self::Metric => (hour as f32 + minute_turn) / 10.0,
        };
        let (hour, period) = if self == Self::Twelve {
            let (pm, hour) = time.hour12();
            (hour, Some(if pm { "PM" } else { "AM" }))
        } else {
            (hour, None)
        };
        Reading {
            hour,
            minute,
            second,
            period,
            hands: [hour_turn, minute_turn, second_turn],
        }
    }

    pub fn until_next_tick(self, time: NaiveTime, seconds: bool) -> Duration {
        let (tick, base) = self.units();
        let interval = if seconds {
            tick
        } else {
            tick * u64::from(base)
        };
        Duration::from_nanos(interval - nanos_since_midnight(time) % interval)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noon_and_midnight() {
        let noon = NaiveTime::from_hms_opt(12, 0, 0).unwrap();
        for (time, period, turn) in [(NaiveTime::MIN, "AM", 0.5), (noon, "PM", 0.0)] {
            let twelve = Format::Twelve.read(time);
            assert_eq!((twelve.hour, twelve.period), (12, Some(period)));
            let full_day = Format::TwentyFour.read(time);
            assert_eq!(full_day.hour, time.hour());
            assert_eq!(full_day.hands, [turn, 0.0, 0.0]);
        }
        assert_eq!(Format::Metric.read(noon).hands, [0.5, 0.0, 0.0]);
    }

    #[test]
    fn smooth_hands_and_ticks_share_the_same_fraction() {
        let time = NaiveTime::from_hms_milli_opt(15, 0, 7, 500).unwrap();
        let reading = Format::Twelve.read(time);
        assert_eq!((reading.hour, reading.second), (3, 7));
        assert_eq!(reading.hands[2], 0.125);
        assert_eq!(
            Format::Twelve.until_next_tick(time, true),
            Duration::from_millis(500)
        );
    }

    #[test]
    fn metric_boundaries_are_exact() {
        let time = NaiveTime::from_hms_milli_opt(0, 1, 26, 400).unwrap();
        let metric = Format::Metric.read(time);
        assert_eq!((metric.hour, metric.minute, metric.second), (0, 1, 0));
        assert_eq!(
            Format::Metric.until_next_tick(time, true),
            Duration::from_millis(864)
        );
        let end = NaiveTime::from_hms_nano_opt(23, 59, 59, 999_999_999).unwrap();
        let metric = Format::Metric.read(end);
        assert_eq!((metric.hour, metric.minute, metric.second), (9, 99, 99));
        assert_eq!(
            Format::Metric.until_next_tick(end, false),
            Duration::from_nanos(1)
        );
    }
}
