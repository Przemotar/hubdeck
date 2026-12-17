//! The date and the time as HubDeck writes them by itself: the screensaver's dial, the clock across the
//! keys, `{date}` and `{time}` in a label. As the computer writes them, or as picked in Settings > Text on
//! the deck (#33: in the US 16.12 reads as the wrong format and 05.12 as May 12). The Clock action has its
//! own 12 and 24 hours.

use std::sync::{OnceLock, RwLock};

use chrono::NaiveDateTime;

/// A short date's format and whether the hours go to 12.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Style {
    date: &'static str,
    h12: bool,
}

const DAY_FIRST: &str = "%d.%m";
const PLAIN: Style = Style { date: DAY_FIRST, h12: false };

static PICKED: RwLock<Picked> = RwLock::new((None, None));

type Picked = (Option<&'static str>, Option<bool>);

/// The user's pick: `dmy` or `mdy`, `24` or `12`; anything else = as the computer.
pub fn set(date: &str, hours: &str) {
    *PICKED.write().unwrap_or_else(|e| e.into_inner()) = picked(date, hours);
}

fn picked(date: &str, hours: &str) -> Picked {
    let date = match date {
        "dmy" => Some(DAY_FIRST),
        "mdy" => Some("%m/%d"),
        _ => None,
    };
    let h12 = match hours {
        "24" => Some(false),
        "12" => Some(true),
        _ => None,
    };
    (date, h12)
}

fn style() -> Style {
    computer().with(*PICKED.read().unwrap_or_else(|e| e.into_inner()))
}

impl Style {
    fn with(self, (date, h12): Picked) -> Style {
        Style { date: date.unwrap_or(self.date), h12: h12.unwrap_or(self.h12) }
    }

    fn time(self, at: NaiveDateTime) -> String {
        at.format(if self.h12 { "%-I:%M %p" } else { "%H:%M" }).to_string()
    }

    fn clock(self, at: NaiveDateTime) -> String {
        at.format(if self.h12 { "%-I:%M" } else { "%H:%M" }).to_string()
    }

    fn under_clock(self, at: NaiveDateTime) -> String {
        at.format(&if self.h12 { format!("%p · {}", self.date) } else { self.date.to_string() }).to_string()
    }
}

pub fn date(at: NaiveDateTime) -> String {
    at.format(style().date).to_string()
}

/// In a label: `16:05` or `4:05 PM`.
pub fn time(at: NaiveDateTime) -> String {
    style().time(at)
}

/// Big on a screen: `16:05` or `4:05`, with no room for AM and PM.
pub fn clock(at: NaiveDateTime) -> String {
    style().clock(at)
}

/// The line under a big clock: the date, after AM or PM when the clock goes to 12.
pub fn under_clock(at: NaiveDateTime) -> String {
    style().under_clock(at)
}

/// How this computer writes them, read once.
fn computer() -> Style {
    static OWN: OnceLock<Style> = OnceLock::new();
    *OWN.get_or_init(|| if cfg!(test) { PLAIN } else { read().unwrap_or(PLAIN) })
}

/// Windows keeps the user's own choice (also one changed by hand in Region) in the registry: `iDate` 0 month first, 1 day first, 2 year first; `iTime` 0 = 12 hours.
#[cfg(windows)]
fn read() -> Option<Style> {
    Some(from_windows(&international("iDate")?, &international("sDate").unwrap_or_default(), &international("iTime").unwrap_or_default()))
}

#[cfg(windows)]
fn international(name: &str) -> Option<String> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::HSTRING;
    let mut buf = [0u16; 16];
    let mut len = std::mem::size_of_val(&buf) as u32;
    // SAFETY: the buffer and its length in bytes live through the call.
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(r"Control Panel\International"), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut len)) };
    got.is_ok().then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).min(buf.len())]).trim_end_matches('\0').to_string())
}

#[cfg(any(windows, test))]
fn from_windows(order: &str, separator: &str, hours: &str) -> Style {
    let date = match (order == "1", separator.trim()) {
        (true, "/") => "%d/%m",
        (true, "-") => "%d-%m",
        (true, _) => DAY_FIRST,
        (false, "-") => "%m-%d",
        (false, ".") => "%m.%d",
        (false, _) => "%m/%d",
    };
    Style { date, h12: hours == "0" }
}

#[cfg(target_os = "macos")]
fn read() -> Option<Style> {
    let ask = |name: &str| {
        let out = std::process::Command::new("defaults").args(["read", "-g", name]).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let mut style = from_locale(&ask("AppleLocale")?);
    // the switch "24-hour time" in System Settings wins over the region
    if ask("AppleICUForce24HourTime").as_deref() == Some("1") {
        style.h12 = false;
    } else if ask("AppleICUForce12HourTime").as_deref() == Some("1") {
        style.h12 = true;
    }
    Some(style)
}

#[cfg(target_os = "linux")]
fn read() -> Option<Style> {
    ["LC_ALL", "LC_TIME", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|v| !v.is_empty())).map(|l| from_locale(&l))
}

/// `en_US`, `en_GB.UTF-8`, `pl_PL@...`: by the country.
#[cfg(any(not(windows), test))]
fn from_locale(locale: &str) -> Style {
    let country = locale.split(['.', '@']).next().unwrap_or_default().rsplit(['_', '-']).next().unwrap_or_default();
    match country {
        "US" | "PH" => Style { date: "%m/%d", h12: true },
        "CA" | "JP" | "CN" | "TW" | "KR" => Style { date: "%m/%d", h12: country == "CA" },
        "AU" | "NZ" | "IN" => Style { date: "%d/%m", h12: true },
        "GB" | "IE" | "FR" | "ES" | "IT" | "PT" | "BR" => Style { date: "%d/%m", h12: false },
        _ => PLAIN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_us_gets_the_month_first_and_twelve_hours() {
        assert_eq!(from_windows("0", "/", "0"), Style { date: "%m/%d", h12: true });
        assert_eq!(from_windows("1", ".", "1"), PLAIN, "Poland as before");
        assert_eq!(from_windows("1", "/", "1").date, "%d/%m");
        assert_eq!(from_windows("2", "-", "1").date, "%m-%d", "Sweden writes the year first");
        assert_eq!(from_locale("en_US.UTF-8"), Style { date: "%m/%d", h12: true });
        assert_eq!(from_locale("en_GB"), Style { date: "%d/%m", h12: false });
        assert_eq!(from_locale("C"), PLAIN);
    }

    #[test]
    fn a_pick_wins_over_the_computer() {
        let at = chrono::NaiveDate::from_ymd_opt(2026, 12, 5).unwrap().and_hms_opt(16, 5, 0).unwrap();
        let all = |s: Style| (s.time(at), s.clock(at), s.under_clock(at));
        let say = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        assert_eq!(all(PLAIN), say("16:05", "16:05", "05.12"));
        assert_eq!(all(PLAIN.with(picked("mdy", "12"))), say("4:05 PM", "4:05", "PM · 12/05"));
        let us = Style { date: "%m/%d", h12: true };
        assert_eq!(us.with(picked("", "")), us);
        assert_eq!(us.with(picked("dmy", "24")), PLAIN);
    }

    #[cfg(windows)]
    #[test]
    fn this_computer_answers() {
        assert!(["0", "1", "2"].contains(&international("iDate").expect("Control Panel\\International").as_str()));
    }
}
