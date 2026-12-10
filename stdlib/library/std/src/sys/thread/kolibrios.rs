use crate::os::kolibrios::process::sleep_ticks;
use crate::time::{Duration, Instant};

pub fn sleep(duration: Duration) {
    if duration.is_zero() {
        return;
    }
    let started = Instant::now();
    loop {
        let remaining = duration.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            return;
        }
        // Function 5 sleeps in centiseconds. Round up and split long sleeps
        // rather than narrowing the user's duration into a single counter.
        let ticks = remaining.as_nanos().div_ceil(10_000_000).min(i32::MAX as u128) as u32;
        sleep_ticks(ticks);
    }
}
