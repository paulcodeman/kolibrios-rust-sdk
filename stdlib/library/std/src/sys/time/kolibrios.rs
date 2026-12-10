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
