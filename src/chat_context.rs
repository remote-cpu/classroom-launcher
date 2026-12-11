//! The everyday facts ChatGPT and Claude give their models with each message:
//! today's date and time on this PC, the user's name and role, and their TTA AI
//! allowance. Without them Chat could not say the time in another city or how
//! much allowance is left.

use serde_json::Value;

const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July",
    "August", "September", "October", "November", "December"];

/// Days since 1970-01-01 to (year, month 1-12, day 1-31).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// "Friday 11 December 2026, 02:07" for a Unix time already shifted to local time.
fn describe(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let (year, month, day) = civil(days);
    let minute = seconds.rem_euclid(86_400) / 60;
    // 1970-01-01 was a Thursday.
    let weekday = WEEKDAYS[(days + 3).rem_euclid(7) as usize];
    format!("{weekday} {day} {} {year}, {:02}:{:02}", MONTHS[month as usize - 1], minute / 60, minute % 60)
}

fn date_only(seconds: i64) -> String {
    let (year, month, day) = civil(seconds.div_euclid(86_400));
    format!("{day} {} {year}", MONTHS[month as usize - 1])
}

fn offset_text(minutes: i64) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let minutes = minutes.abs();
    if minutes % 60 == 0 { format!("UTC{sign}{}", minutes / 60) } else { format!("UTC{sign}{}:{:02}", minutes / 60, minutes % 60) }
}

/// This PC's current offset from UTC in minutes (daylight saving included).
#[cfg(windows)]
fn local_offset_minutes() -> i64 {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime { year: u16, month: u16, weekday: u16, day: u16, hour: u16, minute: u16, second: u16, millis: u16 }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(time: *mut SystemTime);
        fn GetSystemTime(time: *mut SystemTime);
    }
    let (mut local, mut utc) = (SystemTime::default(), SystemTime::default());
    unsafe { GetSystemTime(&mut utc); GetLocalTime(&mut local); }
    let minutes = |t: &SystemTime| i64::from(t.day) * 1440 + i64::from(t.hour) * 60 + i64::from(t.minute);
    let mut difference = minutes(&local) - minutes(&utc);
    // Across a month boundary the day numbers jump; offsets are always within ±14 h.
    if difference > 14 * 60 { difference -= 1440 * ((difference + 720) / 1440); }
    if difference < -14 * 60 { difference += 1440 * ((-difference + 720) / 1440); }
    // Round to the nearest quarter hour (the clocks were read a moment apart).
    (difference as f64 / 15.0).round() as i64 * 15
}
#[cfg(not(windows))]
fn local_offset_minutes() -> i64 { 0 }

/// The [Context] block for one Chat message.
pub fn build(name: Option<&str>, staff: bool, usage: Option<&Value>) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    build_at(now, local_offset_minutes(), name, staff, usage)
}

fn build_at(now: i64, offset: i64, name: Option<&str>, staff: bool, usage: Option<&Value>) -> String {
    let mut lines = vec![
        format!("Now on the user's PC: {} ({}).", describe(now + offset * 60), offset_text(offset)),
        format!("Now in UTC: {}.", describe(now)),
    ];
    let clean = name.map(|name| name.chars().filter(|c| !c.is_control()).take(60).collect::<String>())
        .filter(|name| !name.trim().is_empty());
    lines.push(match clean {
        Some(name) => format!("The user is {name}, {} at The Tech Academy.", if staff { "a staff member" } else { "a student" }),
        None => format!("The user is {} at The Tech Academy.", if staff { "a staff member" } else { "a student" }),
    });
    if let Some(base) = usage.map(|usage| &usage["base"]).filter(|base| base.is_object()) {
        let used = base["used_basis_points"].as_f64().unwrap_or(0.0) / 100.0;
        let ends = base["ends_at"].as_i64().map(|end| format!(", until {}", date_only(end + offset * 60))).unwrap_or_default();
        lines.push(match base["state"].as_str() {
            Some("available") => format!("Their TTA AI allowance: {used:.1}% used, {:.1}% left{ends}. \
The portal shows this under the Code message box too.", (100.0 - used).max(0.0)),
            _ => "Their TTA AI allowance has run out or ended; they can ask their teacher or use their own API key (More options in Code).".into(),
        });
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn describes_the_moment_the_user_and_their_allowance() {
        // 2026-12-10 20:07 UTC is 02:07 on Friday 11 December in Dhaka (UTC+6).
        let now = 1_796_933_220;
        let usage = json!({"base": {"ends_at": 1_797_613_753, "state": "available", "used_basis_points": 524}});
        let text = super::build_at(now, 360, Some("Kobir"), true, Some(&usage));
        assert!(text.contains("Now on the user's PC: Friday 11 December 2026, 02:07 (UTC+6)."), "{text}");
        assert!(text.contains("Now in UTC: Thursday 10 December 2026, 20:07."), "{text}");
        assert!(text.contains("The user is Kobir, a staff member"), "{text}");
        assert!(text.contains("5.2% used, 94.8% left, until 18 December 2026"), "{text}");
        assert!(super::build_at(now, -330, None, false, None).contains("(UTC-5:30)"));
        assert!(super::build_at(now, 0, None, false, Some(&json!({"base": {"state": "expired"}}))).contains("run out or ended"));
    }

    #[test]
    fn reads_this_pcs_offset() {
        assert!(super::local_offset_minutes().abs() <= 14 * 60);
    }
}
