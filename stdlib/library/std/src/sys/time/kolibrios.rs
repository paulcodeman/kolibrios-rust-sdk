use crate::time::Duration;

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Instant(Duration);

impl Instant {
    pub fn now() -> Instant {
        let lo: u32;
        let hi: u32;
        // KolibriOS syscall 26.10, wrapping only after 2^64 ns.
        unsafe {
            core::arch::asm!(
                "int 0x40",
                in("ebx") 10u32,
                inlateout("eax") 26u32 => lo,
                lateout("edx") hi,
                options(nostack)
            );
        }
        Instant(Duration::from_nanos(u64::from(lo) | (u64::from(hi) << 32)))
    }

    pub fn checked_sub_instant(&self, other: &Instant) -> Option<Duration> {
        self.0.checked_sub(other.0)
    }

    pub fn checked_add_duration(&self, other: &Duration) -> Option<Instant> {
        Some(Instant(self.0.checked_add(*other)?))
    }

    pub fn checked_sub_duration(&self, other: &Duration) -> Option<Instant> {
        Some(Instant(self.0.checked_sub(*other)?))
    }
}

fn rtc_bcd(byte: u8) -> Option<u8> {
    let high = byte >> 4;
    let low = byte & 15;
    (high < 10 && low < 10).then_some(high * 10 + low)
}

fn rtc_word(function: u32) -> u32 {
    let value;
    // The RTC calls return packed BCD date/time in EAX.
    unsafe {
        core::arch::asm!("int 0x40", inlateout("eax") function => value, options(nostack));
    }
    value
}

fn decode_rtc(date: u32, clock: u32) -> Option<Duration> {
    let [year, month, day, _] = date.to_le_bytes();
    let [hour, min, sec, _] = clock.to_le_bytes();
    // The stock syscall exposes only two year digits. Like the current SDK
    // UTC clock convention, this runtime interprets the RTC in 2000–2099.
    super::kolibrios_calendar::gregorian_duration(
        2000 + u16::from(rtc_bcd(year)?),
        rtc_bcd(month)?,
        rtc_bcd(day)?,
        rtc_bcd(hour)?,
        rtc_bcd(min)?,
        rtc_bcd(sec)?,
    )
}

pub(super) fn wall_time_duration() -> Duration {
    for _ in 0..8 {
        // Read a stable pair without combining yesterday's date with
        // today's time, or a changing RTC sample with an earlier field.
        let date = rtc_word(29);
        let clock = rtc_word(3);
        if rtc_word(3) == clock && rtc_word(29) == date
            && let Some(duration) = decode_rtc(date, clock)
        {
            return duration;
        }
    }
    panic!("KolibriOS RTC did not return a valid stable date and time");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_bcd_and_calendar_dates() {
        assert_eq!(decode_rtc(0x00140325, 0x00423421), Some(Duration::from_secs(1741988082)));
        assert!(decode_rtc(0x0014032a, 0).is_none());
        assert!(decode_rtc(0x00310225, 0).is_none());
        assert!(decode_rtc(0x00140325, 0x00600000).is_none());
    }
}
