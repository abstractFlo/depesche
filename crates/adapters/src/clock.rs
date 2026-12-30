use depesche_application::ports::Clock;
use jiff::Timestamp;
use jiff::tz::TimeZone;

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> i64 {
        Timestamp::now().as_second()
    }

    fn describe(&self, timestamp: i64) -> String {
        Timestamp::from_second(timestamp).unwrap_or_default().to_zoned_datetime(TimeZone::system()).strftime("%d.%m.%Y um %H:%M").to_string()
    }
}
