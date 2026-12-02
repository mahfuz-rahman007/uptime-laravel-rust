const SEQUENCE: u8 = 0x30;
const VERSION: u8 = 0xa0;
const UTC_TIME: u8 = 0x17;
const GENERALIZED_TIME: u8 = 0x18;

/// The `notAfter` of a DER X.509 certificate as unix seconds, or `None` if the bytes aren't one.
pub fn not_after(der: &[u8]) -> Option<i64> {
    let (_, certificate, _) = tlv(der)?;
    let (_, tbs, _) = tlv(certificate)?;
    let (tag, _, after_first) = tlv(tbs)?;
    // The explicit version is optional (absent in v1 certificates).
    let mut rest = if tag == VERSION { after_first } else { tbs };

    // serial, signature algorithm, issuer
    for _ in 0..3 {
        rest = tlv(rest)?.2;
    }

    let (tag, validity, _) = tlv(rest)?;
    if tag != SEQUENCE {
        return None;
    }

    let (_, _, validity) = tlv(validity)?;
    let (tag, time, _) = tlv(validity)?;

    parse_time(tag, time)
}

/// Splits one element into its tag, content and the bytes after it.
fn tlv(bytes: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, bytes) = bytes.split_first()?;
    let (&first, bytes) = bytes.split_first()?;

    let (len, bytes) = if first < 0x80 {
        (usize::from(first), bytes)
    } else {
        let count = usize::from(first & 0x7f);
        if count == 0 || count > 4 {
            return None;
        }
        let (len, bytes) = bytes.split_at_checked(count)?;
        (len.iter().fold(0, |acc, &b| acc << 8 | usize::from(b)), bytes)
    };

    let (content, rest) = bytes.split_at_checked(len)?;

    Some((tag, content, rest))
}

/// `YYMMDDHHMMSSZ` (UTCTime) or `YYYYMMDDHHMMSSZ` (GeneralizedTime).
fn parse_time(tag: u8, time: &[u8]) -> Option<i64> {
    let (year, time) = match tag {
        UTC_TIME => {
            let (yy, time) = digits(time, 2)?;
            (if yy >= 50 { 1900 + yy } else { 2000 + yy }, time)
        }
        GENERALIZED_TIME => digits(time, 4)?,
        _ => return None,
    };
    let (month, time) = digits(time, 2)?;
    let (day, time) = digits(time, 2)?;
    let (hour, time) = digits(time, 2)?;
    let (minute, time) = digits(time, 2)?;
    let (second, time) = digits(time, 2)?;

    if time != b"Z"
        || !(1..=12).contains(&month)
        || day < 1
        || day > days_in_month(year, month)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }

    Some(days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn digits(bytes: &[u8], count: usize) -> Option<(i64, &[u8])> {
    let (head, rest) = bytes.split_at_checked(count)?;

    head.iter()
        .try_fold(0, |acc, &b| b.is_ascii_digit().then(|| acc * 10 + i64::from(b - b'0')))
        .map(|value| (value, rest))
}

/// Days since 1970-01-01 in the proleptic Gregorian calendar (Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;

    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    const UTC: &[u8] = include_bytes!("../../tests/fixtures/utc.der");
    const GENERAL: &[u8] = include_bytes!("../../tests/fixtures/general.der");

    #[test]
    fn reads_not_after_in_both_time_formats() {
        // 2027-12-02T12:45:07Z (UTCTime) and 2051-07-24T12:45:07Z (GeneralizedTime), per `openssl x509 -enddate`.
        assert_eq!(not_after(UTC), Some(1_827_751_507));
        assert_eq!(not_after(GENERAL), Some(2_573_815_507));
    }

    #[test]
    fn rejects_impossible_calendar_times() {
        assert_eq!(parse_time(GENERALIZED_TIME, b"20300231120000Z"), None);
        assert_eq!(parse_time(GENERALIZED_TIME, b"20300101120060Z"), None);
        assert!(parse_time(GENERALIZED_TIME, b"20280229120000Z").is_some());
        assert_eq!(parse_time(GENERALIZED_TIME, b"21000229120000Z"), None);
    }

    #[test]
    fn no_truncation_or_corruption_panics() {
        for der in [UTC, GENERAL] {
            for end in 0..der.len() {
                assert_eq!(not_after(&der[..end]), None, "truncated at {end}");
            }

            for i in 0..der.len() {
                let mut copy = der.to_vec();
                copy[i] ^= 0xff;
                let _ = not_after(&copy);
            }
        }

        assert_eq!(not_after(b""), None);
        assert_eq!(not_after(b"not a certificate"), None);
        assert_eq!(not_after(&[0x30, 0x84, 0xff, 0xff, 0xff, 0xff]), None);
    }
}
