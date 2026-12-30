use chrono::{DateTime, Local, Utc};
use depesche_application::ports::Clock;

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> i64 {
        Utc::now().timestamp()
    }

    fn describe(&self, timestamp: i64) -> String {
        DateTime::from_timestamp(timestamp, 0).unwrap_or_default().with_timezone(&Local).format("%d.%m.%Y um %H:%M").to_string()
    }
}
