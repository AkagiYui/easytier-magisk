//! One process per mobile profile. The manager owns the pipe and supplies
//! CLOCK_BOOTTIME seconds while dark and unplugged, or zero to resume.
//! No timer, local socket or wake lock is added in the core.
use std::io::{self, BufRead, Write};
use std::sync::{
    Mutex,
    atomic::{AtomicU8, Ordering::Relaxed},
};

const NORMAL: u8 = 0;
const OBSERVING: u8 = 1;
const QUIET: u8 = 2;
const DEEP: u8 = 3;
const BUSY: u8 = 4;
static MODE: AtomicU8 = AtomicU8::new(NORMAL);
static SINCE: Mutex<u64> = Mutex::new(0);

pub(crate) fn waiting_for_data() -> bool {
    matches!(MODE.load(Relaxed), OBSERVING | QUIET | DEEP)
}
pub(crate) fn saving() -> bool {
    matches!(MODE.load(Relaxed), QUIET | DEEP)
}
pub(crate) fn deep() -> bool {
    MODE.load(Relaxed) == DEEP
}
fn transition(next: u8) {
    let old = MODE.swap(next, Relaxed);
    fn stage(m: u8) -> u8 {
        match m {
            QUIET => 1,
            DEEP => 2,
            _ => 0,
        }
    }
    if stage(old) != stage(next) {
        let _ = writeln!(io::stdout().lock(), "ETM_POWER {}", stage(next));
    }
}

// Only the first payload packet after each sample needs to take the lock.
// A new flow need not wait for a supervisor tick to initiate P2P again.
pub(crate) fn traffic() {
    let _guard = SINCE.lock().unwrap();
    if waiting_for_data() {
        transition(BUSY);
    }
}
fn sample(now: u64) {
    let mut since = SINCE.lock().unwrap();
    if now == 0 {
        *since = 0;
        transition(NORMAL);
        return;
    }
    if *since == 0 || now < *since || MODE.load(Relaxed) == BUSY {
        *since = now;
    }
    transition(match now - *since {
        0..300 => OBSERVING,
        300..900 => QUIET,
        _ => DEEP,
    });
}
pub fn start() {
    if std::env::var("ETM_POWER_PIPE").as_deref() != Ok("1") {
        return;
    }
    std::thread::Builder::new()
        .name("mobile-power".into())
        .spawn(|| {
            for line in io::stdin().lock().lines().map_while(Result::ok) {
                sample(line.parse().unwrap_or(0));
            }
            sample(0);
        })
        .expect("mobile power pipe");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_traffic_resume_and_clock_reset() {
        sample(100);
        sample(399);
        assert!(!saving());
        sample(400);
        assert!(saving() && !deep());
        sample(999);
        assert!(!deep());
        sample(1000);
        assert!(deep());
        traffic();
        assert!(!saving());
        sample(1200);
        sample(1499);
        assert!(!saving());
        sample(1500);
        assert!(saving());
        sample(14);
        assert!(!saving());
        sample(914);
        assert!(deep());
        sample(0);
        assert!(!waiting_for_data());
        sample(8000);
        assert!(!saving());
        sample(0);
    }
}
