//! Health payloads and time helpers shared by all Mzansi services.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use zbus::zvariant::{OwnedValue, Value};

/// Seconds since the Unix epoch (0 if the clock is before the epoch).
pub fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

/// Convert days since 1970-01-01 into a `(year, month, day)` civil date.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let month = u32::try_from(month).unwrap_or(1);
    let day = u32::try_from(day).unwrap_or(1);
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// Current UTC time formatted as an RFC 3339 timestamp (`YYYY-MM-DDTHH:MM:SSZ`).
pub fn now_rfc3339() -> String {
    let seconds = unix_seconds();
    let days = i64::try_from(seconds / 86_400).unwrap_or(0);
    let time = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        time / 3600,
        (time % 3600) / 60,
        time % 60
    )
}

fn owned(value: Value<'static>) -> OwnedValue {
    OwnedValue::try_from(value).unwrap_or_else(|_| {
        // All values passed here are simple strings/numbers, which always
        // convert into an owned value; this fallback only satisfies the type.
        OwnedValue::try_from(Value::from("")).expect("empty string is a valid owned value")
    })
}

/// Build the `a{sv}` health map returned by every service's `Health()` method.
///
/// Keys: `service`, `version`, `status` (`ok` or `degraded`), `uptime_seconds`,
/// `backend`, `detail`.
pub fn health_map(
    service: &str,
    version: &str,
    status: &str,
    uptime_seconds: u64,
    backend: &str,
    detail: &str,
) -> HashMap<String, OwnedValue> {
    let mut map = HashMap::new();
    map.insert(
        "service".to_string(),
        owned(Value::from(service.to_owned())),
    );
    map.insert(
        "version".to_string(),
        owned(Value::from(version.to_owned())),
    );
    map.insert("status".to_string(), owned(Value::from(status.to_owned())));
    map.insert(
        "uptime_seconds".to_string(),
        owned(Value::from(uptime_seconds)),
    );
    map.insert(
        "backend".to_string(),
        owned(Value::from(backend.to_owned())),
    );
    map.insert("detail".to_string(), owned(Value::from(detail.to_owned())));
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc3339_format_is_well_formed() {
        let stamp = now_rfc3339();
        assert_eq!(stamp.len(), 20, "unexpected timestamp {stamp}");
        assert!(stamp.ends_with('Z'));
        assert_eq!(&stamp[4..5], "-");
        assert_eq!(&stamp[10..11], "T");
    }

    #[test]
    fn health_map_contains_contract_keys() {
        let map = health_map("mzansi-test", "0.1.0", "ok", 42, "fixture", "all good");
        for key in [
            "service",
            "version",
            "status",
            "uptime_seconds",
            "backend",
            "detail",
        ] {
            assert!(map.contains_key(key), "missing {key}");
        }
    }

    #[test]
    fn civil_dates_match_known_values() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
    }
}
