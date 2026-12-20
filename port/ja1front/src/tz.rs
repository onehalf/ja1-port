//! Insert #15159 (#93): the local time zone for the quick save keeper's times (AUTO names, KEPT.TXT, the sheet
//! help line). Port code, no crate: a TZif file (RFC 8536; version 1 32-bit or version 2+ 64-bit transitions, and the
//! POSIX TZ footer for times after the last transition). Unix: `$TZ` (`:path`, a zone name under the zoneinfo
//! folder, or a POSIX TZ string) else the system's localtime file. Windows (the build of #38): `$TZ` POSIX TZ
//! rule if set, else `kernel32::GetTimeZoneInformation` (UTC on error). Other systems: UTC. Read once per start.

use std::path::Path;

/// One time zone: transition times (seconds since 1970, UTC), the type of each, the UTC offsets of the types, and
/// the POSIX rule for times after the last transition.
#[derive(Debug, Clone, PartialEq)]
pub struct Zone {
    trans: Vec<i64>,
    idx: Vec<u8>,
    offs: Vec<i32>,
    rule: Option<Rule>,
}

/// A POSIX TZ rule: standard UTC offset, and an optional daylight part (its offset and its start and end).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    std: i32,
    dst: Option<(i32, When, When)>,
}

/// `Mm.w.d/time`: month m, week w (5 = last), weekday d (0 = Sunday), seconds after local midnight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct When {
    m: i64,
    w: i64,
    d: i64,
    t: i64,
}

fn be32(b: &[u8], o: usize) -> Option<i64> {
    Some(i32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?) as i64)
}

fn be64(b: &[u8], o: usize) -> Option<i64> {
    Some(i64::from_be_bytes(b.get(o..o + 8)?.try_into().ok()?))
}

/// A TZif file's zone (None for bytes that are not TZif).
pub fn parse_tzif(b: &[u8]) -> Option<Zone> {
    let head = |o: usize| -> Option<[usize; 6]> {
        if b.get(o..o + 4)? != b"TZif" {
            return None;
        }
        let mut c = [0usize; 6];
        for (k, v) in c.iter_mut().enumerate() {
            *v = be32(b, o + 20 + 4 * k)? as u32 as usize;
        }
        Some(c)
    };
    let [isut, isstd, leap, timecnt, typecnt, charcnt] = head(0)?;
    let v1_len = timecnt * 5 + typecnt * 6 + charcnt + leap * 8 + isstd + isut;
    let (o, tsz, [_, _, _, timecnt, typecnt, _]) = if b[4] >= b'2' {
        let o2 = 44 + v1_len;
        (o2 + 44, 8, head(o2)?)
    } else {
        (44, 4, [isut, isstd, leap, timecnt, typecnt, charcnt])
    };
    let [isut2, isstd2, leap2, _, _, charcnt2] = head(o - 44)?;
    if typecnt == 0 {
        return None;
    }
    let mut trans = Vec::with_capacity(timecnt);
    for k in 0..timecnt {
        trans.push(if tsz == 8 { be64(b, o + 8 * k)? } else { be32(b, o + 4 * k)? });
    }
    let io = o + tsz * timecnt;
    let idx = b.get(io..io + timecnt)?.to_vec();
    let to = io + timecnt;
    let offs = (0..typecnt).map(|k| be32(b, to + 6 * k).map(|v| v as i32)).collect::<Option<Vec<_>>>()?;
    if idx.iter().any(|&i| i as usize >= typecnt) {
        return None;
    }
    let mut rule = None;
    if tsz == 8 {
        let end = to + 6 * typecnt + charcnt2 + leap2 * 12 + isstd2 + isut2;
        if let Some(f) = b.get(end..) {
            if f.first() == Some(&b'\n') {
                let s = f[1..].split(|&c| c == b'\n').next().unwrap_or(&[]);
                rule = std::str::from_utf8(s).ok().and_then(parse_rule);
            }
        }
    }
    Some(Zone { trans, idx, offs, rule })
}

/// A POSIX TZ string (e.g. `CST6CDT,M3.2.0,M11.1.0`). None when it is empty or not understood (Jn / n day forms
/// are not read: no zone in use has them).
pub fn parse_rule(s: &str) -> Option<Rule> {
    let b = s.as_bytes();
    let mut i = 0;
    let name = |i: &mut usize| -> Option<()> {
        if b.get(*i) == Some(&b'<') {
            *i += b[*i..].iter().position(|&c| c == b'>')? + 1;
        } else {
            let n = b[*i..].iter().take_while(|c| c.is_ascii_alphabetic()).count();
            if n < 3 {
                return None;
            }
            *i += n;
        }
        Some(())
    };
    // [+-]hh[:mm[:ss]] -> seconds
    let num = |i: &mut usize| -> Option<i64> {
        let neg = match b.get(*i) {
            Some(b'-') => { *i += 1; true }
            Some(b'+') => { *i += 1; false }
            _ => false,
        };
        let mut v = 0i64;
        for (k, mul) in [3600i64, 60, 1].into_iter().enumerate() {
            if k > 0 {
                if b.get(*i) != Some(&b':') {
                    break;
                }
                *i += 1;
            }
            let n = b[*i..].iter().take_while(|c| c.is_ascii_digit()).count();
            if n == 0 {
                return None;
            }
            v += std::str::from_utf8(&b[*i..*i + n]).ok()?.parse::<i64>().ok()? * mul;
            *i += n;
        }
        Some(if neg { -v } else { v })
    };
    name(&mut i)?;
    let std = -(num(&mut i)? as i32);
    if i == b.len() {
        return Some(Rule { std, dst: None });
    }
    name(&mut i)?;
    let dst_off = if b.get(i).is_some_and(|c| c.is_ascii_digit() || *c == b'+' || *c == b'-') { -(num(&mut i)? as i32) } else { std + 3600 };
    let when = |i: &mut usize| -> Option<When> {
        if b.get(*i) != Some(&b',') || b.get(*i + 1) != Some(&b'M') {
            return None;
        }
        *i += 2;
        let mut p = [0i64; 3];
        for (k, v) in p.iter_mut().enumerate() {
            if k > 0 {
                if b.get(*i) != Some(&b'.') {
                    return None;
                }
                *i += 1;
            }
            let n = b[*i..].iter().take_while(|c| c.is_ascii_digit()).count();
            *v = std::str::from_utf8(&b[*i..*i + n]).ok()?.parse().ok()?;
            *i += n;
        }
        let t = if b.get(*i) == Some(&b'/') { *i += 1; num(i)? } else { 7200 };
        ((1..=12).contains(&p[0]) && (1..=5).contains(&p[1]) && p[2] <= 6).then_some(When { m: p[0], w: p[1], d: p[2], t })
    };
    let (a, z) = (when(&mut i)?, when(&mut i)?);
    (i == b.len()).then_some(Rule { std, dst: Some((dst_off, a, z)) })
}

/// Days since 1970-01-01 of a civil date (proleptic Gregorian).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil year of `secs` (UTC).
fn year_of(secs: i64) -> i64 {
    let z = secs.div_euclid(86400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    yoe + era * 400 + (mp >= 10) as i64
}

impl When {
    /// Local seconds since 1970 of this rule's moment in year `y` (local wall time).
    fn local(&self, y: i64) -> i64 {
        let first = days_from_civil(y, self.m, 1);
        let wd = (first + 4).rem_euclid(7); // 1970-01-01 was a Thursday
        let mut day = first + (self.d - wd).rem_euclid(7) + 7 * (self.w - 1);
        let next = if self.m == 12 { days_from_civil(y + 1, 1, 1) } else { days_from_civil(y, self.m + 1, 1) };
        while day >= next {
            day -= 7;
        }
        day * 86400 + self.t
    }
}

impl Rule {
    /// The UTC offset at `secs` (UTC).
    pub fn offset(&self, secs: i64) -> i32 {
        let Some((dst, a, z)) = self.dst else { return self.std };
        let y = year_of(secs + self.std as i64);
        let start = a.local(y) - self.std as i64;
        let end = z.local(y) - dst as i64;
        let on = if start < end { start <= secs && secs < end } else { !(end <= secs && secs < start) };
        if on { dst } else { self.std }
    }
}

impl Zone {
    /// The zone of a POSIX rule only.
    pub fn of_rule(r: Rule) -> Zone {
        Zone { trans: Vec::new(), idx: Vec::new(), offs: vec![r.std], rule: Some(r) }
    }

    /// The UTC offset in seconds at `secs` (UTC).
    pub fn offset(&self, secs: i64) -> i32 {
        let n = self.trans.partition_point(|&t| t <= secs);
        if n == self.trans.len() {
            if let Some(r) = self.rule {
                return r.offset(secs);
            }
        }
        if n == 0 {
            return self.offs[0];
        }
        self.offs[self.idx[n - 1] as usize]
    }
}

/// The zone of `$TZ` (value `tz`) or of the system file: a `:path`, a zone name under `dir` (the zoneinfo folder), a
/// POSIX TZ string; no TZ = `local` (the system's localtime file). None = no zone (UTC).
pub fn zone_of(tz: Option<&str>, dir: &Path, local: &Path) -> Option<Zone> {
    let file = |p: &Path| std::fs::read(p).ok().and_then(|b| parse_tzif(&b));
    match tz {
        None => file(local),
        Some(s) if s.is_empty() => None,
        Some(s) => match s.strip_prefix(':') {
            Some(p) if p.starts_with('/') => file(Path::new(p)),
            Some(p) => file(&dir.join(p)),
            None if !s.contains("..") && !s.starts_with('/') && s.contains('/') => file(&dir.join(s)),
            None => parse_rule(s).map(Zone::of_rule).or_else(|| file(&dir.join(s))),
        },
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct WinSystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    millis: u16,
}

#[cfg_attr(not(windows), allow(dead_code))]
#[repr(C)]
#[derive(Clone, Copy)]
struct WinTimeZoneInformation {
    bias: i32,
    standard_name: [u16; 32],
    standard_date: WinSystemTime,
    standard_bias: i32,
    daylight_name: [u16; 32],
    daylight_date: WinSystemTime,
    daylight_bias: i32,
}

#[cfg_attr(not(windows), allow(dead_code))]
fn win_when(st: &WinSystemTime) -> Option<When> {
    if st.year != 0 || !(1..=12).contains(&st.month) || !(1..=5).contains(&st.day) || st.day_of_week > 6
        || st.hour > 23 || st.minute > 59 || st.second > 59
    {
        return None;
    }
    Some(When {
        m: st.month as i64,
        w: st.day as i64,
        d: st.day_of_week as i64,
        t: st.hour as i64 * 3600 + st.minute as i64 * 60 + st.second as i64,
    })
}

#[cfg_attr(not(windows), allow(dead_code))]
fn rule_from_win_tzi(id: u32, tzi: &WinTimeZoneInformation) -> Option<Rule> {
    // TIME_ZONE_ID_UNKNOWN = 0, TIME_ZONE_ID_STANDARD = 1, TIME_ZONE_ID_DAYLIGHT = 2, INVALID = u32::MAX
    if id > 2 {
        return None;
    }
    // MSDN: UTC = local + bias (minutes). StandardBias is ignored when StandardDate.wMonth == 0.
    let std_min = if tzi.standard_date.month != 0 { tzi.bias.checked_add(tzi.standard_bias)? } else { tzi.bias };
    let std = std_min.checked_mul(-60)?;
    if id == 0 || tzi.standard_date.month == 0 || tzi.daylight_date.month == 0 {
        return Some(Rule { std, dst: None });
    }
    let dst_min = tzi.bias.checked_add(tzi.daylight_bias)?;
    let dst_off = dst_min.checked_mul(-60)?;
    match (win_when(&tzi.daylight_date), win_when(&tzi.standard_date)) {
        (Some(a), Some(z)) => Some(Rule { std, dst: Some((dst_off, a, z)) }),
        _ => Some(Rule { std: if id == 2 { dst_off } else { std }, dst: None }),
    }
}

#[cfg(windows)]
fn windows_local() -> Option<Zone> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetTimeZoneInformation(info: *mut WinTimeZoneInformation) -> u32;
    }
    let mut tzi: WinTimeZoneInformation = unsafe { std::mem::zeroed() };
    let id = unsafe { GetTimeZoneInformation(&mut tzi) };
    rule_from_win_tzi(id, &tzi).map(Zone::of_rule)
}

/// The zone of this program run (read once).
pub fn local() -> Option<&'static Zone> {
    static Z: std::sync::OnceLock<Option<Zone>> = std::sync::OnceLock::new();
    Z.get_or_init(|| {
        #[cfg(unix)]
        {
            let root = Path::new("/");
            zone_of(std::env::var("TZ").ok().as_deref(), &root.join("usr").join("share").join("zoneinfo"), &root.join("etc").join("localtime"))
        }
        #[cfg(windows)]
        {
            match std::env::var("TZ").ok().as_deref() {
                Some("") => None,
                Some(s) => parse_rule(s).map(Zone::of_rule).or_else(windows_local),
                None => windows_local(),
            }
        }
        #[cfg(not(any(unix, windows)))]
        {
            None
        }
    })
    .as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chicago() -> Zone {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("data").join("America_Chicago.tzif");
        parse_tzif(&std::fs::read(p).unwrap()).unwrap()
    }

    #[test]
    fn chicago_offsets() {
        let z = chicago();
        // 2026-11-30 18:29 CST = 2026-12-01 00:29 UTC
        assert_eq!(z.offset(1_796_084_975), -6 * 3600);
        // DST change 2026-03-08 02:00 CST -> CDT (08:00 UTC), 2026-11-01 02:00 CDT -> CST (07:00 UTC)
        let mar = days_from_civil(2026, 3, 8) * 86400 + 8 * 3600;
        let nov = days_from_civil(2026, 11, 1) * 86400 + 7 * 3600;
        assert_eq!([z.offset(mar - 1), z.offset(mar)], [-6 * 3600, -5 * 3600]);
        assert_eq!([z.offset(nov - 1), z.offset(nov)], [-5 * 3600, -6 * 3600]);
        // the rule alone (a slim file / a TZ string) gives the same, also after the file's last transition
        let r = parse_rule("CST6CDT,M3.2.0,M11.1.0").unwrap();
        assert_eq!(z.rule, Some(r));
        for t in [mar - 1, mar, nov - 1, nov, 1_796_084_975] {
            assert_eq!(r.offset(t), z.offset(t), "{t}");
        }
        let y2050 = days_from_civil(2050, 7, 1) * 86400;
        assert_eq!([z.offset(y2050), r.offset(y2050)], [-5 * 3600, -5 * 3600]);
        // 1880: before the 1883 change to standard time = local mean time -5:50:36
        assert_eq!([z.offset(days_from_civil(1880, 1, 1) * 86400), z.offset(days_from_civil(1900, 1, 1) * 86400)], [-21036, -21600]);
    }

    #[test]
    fn rules_and_files() {
        assert_eq!(parse_rule("UTC0"), Some(Rule { std: 0, dst: None }));
        assert_eq!(parse_rule("<+0530>-5:30").map(|r| r.std), Some(19800));
        // southern hemisphere: DST from October to April
        let r = parse_rule("AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap();
        let jan = days_from_civil(2026, 1, 15) * 86400;
        let jul = days_from_civil(2026, 7, 15) * 86400;
        assert_eq!([r.offset(jan), r.offset(jul)], [11 * 3600, 10 * 3600]);
        assert_eq!([parse_rule(""), parse_rule("C"), parse_rule("CST6CDT,J60,J300")], [None, None, None]);
        // bad or missing file = no zone (UTC)
        assert_eq!(parse_tzif(b"TZif2 short"), None);
        assert_eq!(parse_tzif(b"not a zone file at all, no magic here........"), None);
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("data");
        assert_eq!(zone_of(None, &dir, &dir.join("nope")), None);
        assert_eq!(zone_of(Some(""), &dir, &dir.join("nope")), None);
        assert_eq!(zone_of(Some("America_Chicago.tzif"), &dir, &dir.join("nope")), Some(chicago()));
        assert_eq!(zone_of(None, &dir, &dir.join("America_Chicago.tzif")), Some(chicago()));
        assert_eq!(zone_of(Some("CST6CDT,M3.2.0,M11.1.0"), &dir, &dir.join("nope")).map(|z| z.offset(0)), Some(-6 * 3600));
        // a version 1 file (32-bit times, no footer): only the first part
        let b = std::fs::read(dir.join("America_Chicago.tzif")).unwrap();
        let mut v1 = b.clone();
        v1[4] = 0;
        let z1 = parse_tzif(&v1).unwrap();
        assert_eq!((z1.rule, z1.offset(1_796_084_975)), (None, -6 * 3600));
    }

    #[test]
    fn windows_tzi_rules() {
        assert_eq!(std::mem::size_of::<WinSystemTime>(), 16);
        assert_eq!(std::mem::size_of::<WinTimeZoneInformation>(), 172);
        let st = |year, month, day_of_week, day, hour| WinSystemTime {
            year, month, day_of_week, day, hour, ..Default::default()
        };
        let tzi = |bias, standard_bias, daylight_bias, standard_date, daylight_date| WinTimeZoneInformation {
            bias, standard_name: [0; 32], standard_date, standard_bias,
            daylight_name: [0; 32], daylight_date, daylight_bias,
        };
        // US Central: CST6CDT,M3.2.0,M11.1.0
        let central = tzi(360, 0, -60, st(0, 11, 0, 1, 2), st(0, 3, 0, 2, 2));
        let r_central = rule_from_win_tzi(1, &central).unwrap();
        assert_eq!(r_central, parse_rule("CST6CDT,M3.2.0,M11.1.0").unwrap());
        let z_chi = chicago();
        let mar = days_from_civil(2026, 3, 8) * 86400 + 8 * 3600;
        let nov = days_from_civil(2026, 11, 1) * 86400 + 7 * 3600;
        for t in [mar - 1, mar, nov - 1, nov] {
            assert_eq!(r_central.offset(t), z_chi.offset(t), "{t}");
        }
        // Sydney Southern Hemisphere: AEST-10AEDT,M10.1.0,M4.1.0/3
        let sydney = tzi(-600, 0, -60, st(0, 4, 0, 1, 3), st(0, 10, 0, 1, 2));
        let r_syd = rule_from_win_tzi(2, &sydney).unwrap();
        assert_eq!(r_syd, parse_rule("AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap());
        assert_eq!(r_syd.offset(days_from_civil(2026, 1, 15) * 86400), 11 * 3600);
        assert_eq!(r_syd.offset(days_from_civil(2026, 7, 15) * 86400), 10 * 3600);
        // Fixed-offset zones (month == 0 or id == 0)
        let none = WinSystemTime::default();
        assert_eq!(rule_from_win_tzi(0, &tzi(420, 0, 0, none, none)), Some(Rule { std: -7 * 3600, dst: None }));
        assert_eq!(rule_from_win_tzi(0, &tzi(-540, 0, 0, none, none)), Some(Rule { std: 9 * 3600, dst: None }));
        assert_eq!(rule_from_win_tzi(0, &tzi(0, 0, 0, none, none)), Some(Rule { std: 0, dst: None }));
        // Fixed-year transition date fallback
        let abs = tzi(360, 0, -60, st(2026, 11, 0, 1, 2), st(2026, 3, 0, 8, 2));
        assert_eq!(rule_from_win_tzi(1, &abs), Some(Rule { std: -6 * 3600, dst: None }));
        assert_eq!(rule_from_win_tzi(2, &abs), Some(Rule { std: -5 * 3600, dst: None }));
        // Invalid status
        assert_eq!(rule_from_win_tzi(u32::MAX, &central), None);
        assert_eq!(rule_from_win_tzi(3, &central), None);
    }
}
