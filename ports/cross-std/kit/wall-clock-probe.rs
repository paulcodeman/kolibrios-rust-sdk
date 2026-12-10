use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn main() {
    // QEMU is configured with a fixed UTC RTC base, in an isolated guest.
    let first = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let elapsed = Instant::now();
    std::thread::sleep(Duration::ZERO);
    let nap = Duration::from_millis(11);
    std::thread::sleep(nap);
    assert!(elapsed.elapsed() >= nap);
    let second = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    assert!(first >= Duration::from_secs(1741988052));
    assert!(second <= Duration::from_secs(1741988142));
    assert!(second >= first);
    println!("KOLIBRI WALL CLOCK: PASS");
}
