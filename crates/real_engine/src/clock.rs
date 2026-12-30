//! The time on the clock of whoever plays or edits.

/// The hour with its minutes, from 0 to 24, and the month from 1 to 12, where the user
/// is. Noon in June if the computer does not say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocalTime {
    pub hour: f32,
    pub month: u32,
}

impl LocalTime {
    pub fn now() -> Self {
        let (month, hour, minute, second) = read().unwrap_or((6, 12, 0, 0));
        Self {
            hour: hour as f32 + minute as f32 / 60.0 + second as f32 / 3600.0,
            month,
        }
    }
}

#[cfg(windows)]
fn read() -> Option<(u32, u32, u32, u32)> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(time: *mut [u16; 8]);
    }
    let mut time = [0u16; 8];
    // SAFETY: Windows fills a SYSTEMTIME, which is eight numbers of 16 bits.
    unsafe { GetLocalTime(&mut time) };
    let [_, month, _, _, hour, minute, second, _] = time.map(u32::from);
    Some((month, hour, minute, second))
}

#[cfg(target_arch = "wasm32")]
fn read() -> Option<(u32, u32, u32, u32)> {
    let now = js_sys::Date::new_0();
    Some((
        now.get_month() + 1,
        now.get_hours(),
        now.get_minutes(),
        now.get_seconds(),
    ))
}

#[cfg(unix)]
fn read() -> Option<(u32, u32, u32, u32)> {
    // SAFETY: both get places for one value each, and the answer is only read if there is one.
    let time = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut time = std::mem::zeroed::<libc::tm>();
        (!libc::localtime_r(&now, &mut time).is_null()).then_some(time)
    }?;
    let [month, hour, minute, second] =
        [time.tm_mon + 1, time.tm_hour, time.tm_min, time.tm_sec].map(|part| part as u32);
    Some((month, hour, minute, second))
}

#[cfg(not(any(windows, unix, target_arch = "wasm32")))]
fn read() -> Option<(u32, u32, u32, u32)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_shows_a_time_of_a_day() {
        let now = LocalTime::now();
        assert!((0.0..24.1).contains(&now.hour) && (1..=12).contains(&now.month));
    }
}
