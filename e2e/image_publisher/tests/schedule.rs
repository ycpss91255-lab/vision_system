use std::time::{Duration, Instant};

use e2e_image_publisher::next_deadline;

const PERIOD: Duration = Duration::from_millis(100);

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn on_time_schedules_one_period_after_deadline() {
    let t0 = Instant::now();
    assert_eq!(next_deadline(t0, PERIOD, t0), t0 + PERIOD);
}

#[test]
fn slightly_late_keeps_fixed_cadence() {
    let t0 = Instant::now();
    assert_eq!(next_deadline(t0, PERIOD, t0 + ms(30)), t0 + PERIOD);
}

#[test]
fn lagging_several_periods_drops_missed_frames_and_restarts_from_now() {
    let t0 = Instant::now();
    let now = t0 + ms(350);
    assert_eq!(next_deadline(t0, PERIOD, now), now + PERIOD);
}

#[test]
fn next_deadline_is_always_after_now() {
    let t0 = Instant::now();
    for lag in [0, 1, 50, 99, 100, 101, 199, 200, 1000] {
        let now = t0 + ms(lag);
        let next = next_deadline(t0, PERIOD, now);
        assert!(next > now, "lag {lag} ms: next not after now");
        assert!(
            next <= now + PERIOD,
            "lag {lag} ms: next more than one period away"
        );
    }
}
