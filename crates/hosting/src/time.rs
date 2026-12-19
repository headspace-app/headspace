//! GitHub's timestamps (`2024-01-02T03:04:05Z`) as seconds since the epoch.

/// Seconds since the epoch, or 0 when the text is not such a timestamp.
pub fn parse_time(s: &str) -> i64 {
    let b = s.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' {
        return 0;
    }
    let num = |r: std::ops::Range<usize>| s.get(r).and_then(|t| t.parse::<i64>().ok());
    let (Some(y), Some(m), Some(d), Some(hh), Some(mm), Some(ss)) = (
        num(0..4),
        num(5..7),
        num(8..10),
        num(11..13),
        num(14..16),
        num(17..19),
    ) else {
        return 0;
    };
    // Days from 1970-01-01 (Howard Hinnant's days_from_civil).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let mut t = days * 86_400 + hh * 3600 + mm * 60 + ss;
    // An offset instead of Z (`+02:00`).
    if let Some(sign) = s[19..].find(['+', '-']).map(|i| 19 + i) {
        if let (Some(oh), Some(om)) = (num(sign + 1..sign + 3), num(sign + 4..sign + 6)) {
            let off = oh * 3600 + om * 60;
            t += if &s[sign..=sign] == "+" { -off } else { off };
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::parse_time;

    #[test]
    fn parses_github_times() {
        assert_eq!(parse_time("1970-01-01T00:00:00Z"), 0);
        assert_eq!(parse_time("2024-01-02T03:04:05Z"), 1_704_164_645);
        assert_eq!(parse_time("2000-02-29T12:00:00Z"), 951_825_600);
        assert_eq!(parse_time("2024-01-02T05:04:05+02:00"), 1_704_164_645);
        assert_eq!(parse_time(""), 0);
        assert_eq!(parse_time("yesterday at noon!!"), 0);
    }
}
