//! Input validation and log sanitising shared by Mzansi services.
//!
//! Services never forward raw caller strings to subprocesses, filesystems or
//! option positions. Package names and search queries are validated against
//! strict character allow-lists before use.

/// Maximum accepted package name length (Debian policy allows 128; stay tight).
pub const MAX_PACKAGE_NAME: usize = 80;
/// Maximum accepted search query length.
pub const MAX_SEARCH_QUERY: usize = 64;
/// Maximum log tail kept in job status responses.
pub const MAX_LOG_TAIL: usize = 4000;

/// Validate a Debian package name.
///
/// Accepts only lowercase ASCII letters, digits and `+`, `-`, `.`; must start
/// with an alphanumeric character (so it can never be parsed as an option) and
/// must be at least two characters long.
pub fn validate_package_name(name: &str) -> Result<(), String> {
    if name.len() < 2 || name.len() > MAX_PACKAGE_NAME {
        return Err(format!(
            "package name must be 2..={MAX_PACKAGE_NAME} characters"
        ));
    }
    let mut chars = name.chars();
    let first = chars.next().unwrap_or_default();
    if !first.is_ascii_lowercase() && !first.is_ascii_digit() {
        return Err("package name must start with a lowercase letter or digit".to_string());
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '-' | '.'))
    {
        return Err("package name contains characters outside [a-z0-9+-.]".to_string());
    }
    Ok(())
}

/// Validate a package search query (letters, digits, spaces and `+-._`).
pub fn validate_search_query(query: &str) -> Result<String, String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err("search query must not be empty".to_string());
    }
    if trimmed.len() > MAX_SEARCH_QUERY {
        return Err(format!(
            "search query must be at most {MAX_SEARCH_QUERY} characters"
        ));
    }
    if trimmed.starts_with('-') {
        return Err("search query must not start with '-'".to_string());
    }
    if let Some(bad) = trimmed
        .chars()
        .find(|c| !(c.is_ascii_alphanumeric() || matches!(c, ' ' | '+' | '-' | '.' | '_')))
    {
        return Err(format!(
            "search query contains a disallowed character: {bad:?}"
        ));
    }
    Ok(trimmed.to_string())
}

/// Sanitise the tail of a process log: strip ANSI escape sequences and control
/// characters, drop carriage returns, and keep only the last `max_bytes` bytes.
pub fn sanitize_log_tail(raw: &str, max_bytes: usize) -> String {
    let mut cleaned = String::with_capacity(raw.len().min(max_bytes));
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            // Skip CSI sequences: ESC [ ... final byte in @..~
            if chars.peek() == Some(&'[') {
                chars.next();
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
            continue;
        }
        if c == '\r' {
            continue;
        }
        if c == '\n' || c == '\t' || !c.is_control() {
            cleaned.push(c);
        }
    }
    if cleaned.len() <= max_bytes {
        return cleaned;
    }
    let mut start = cleaned.len() - max_bytes;
    while !cleaned.is_char_boundary(start) {
        start += 1;
    }
    cleaned[start..].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_package_names() {
        for name in [
            "bash",
            "mzansi-testpkg",
            "libstdc++6",
            "g++-13",
            "python3.12-minimal",
        ] {
            assert!(validate_package_name(name).is_ok(), "rejected {name}");
        }
    }

    #[test]
    fn rejects_option_like_and_malformed_names() {
        for name in [
            "",
            "a",
            "-y",
            "--reinstall",
            "Bash",
            "foo bar",
            "foo;rm",
            "foo/bar",
            "foo=1.0",
            "ä",
        ] {
            assert!(validate_package_name(name).is_err(), "accepted {name:?}");
        }
        assert!(validate_package_name(&"a".repeat(MAX_PACKAGE_NAME + 1)).is_err());
    }

    #[test]
    fn query_validation_trims_and_limits() {
        assert_eq!(validate_search_query("  mzansi  ").unwrap(), "mzansi");
        assert_eq!(validate_search_query("libstdc++ 6").unwrap(), "libstdc++ 6");
        assert!(validate_search_query("   ").is_err());
        assert!(validate_search_query("-y").is_err());
        assert!(validate_search_query("--help").is_err());
        assert!(validate_search_query("foo;bar").is_err());
        assert!(validate_search_query("$(id)").is_err());
        assert!(validate_search_query(&"x".repeat(65)).is_err());
    }

    #[test]
    fn log_sanitising_strips_escapes_and_control_chars() {
        let raw = "\u{1b}[32mUnpacking\u{1b}[0m foo\r\nSetting up foo\u{0007}\n";
        let cleaned = sanitize_log_tail(raw, 1000);
        assert_eq!(cleaned, "Unpacking foo\nSetting up foo\n");
        let long = "a".repeat(50) + &"b".repeat(50);
        let tail = sanitize_log_tail(&long, 10);
        assert_eq!(tail, "bbbbbbbbbb");
    }
}
