use once_cell::sync::Lazy;
use regex::Regex;

pub const BROWSER_RELOGIN_REQUIRED: &str = "APP_BROWSER_RELOGIN_REQUIRED";
pub const MEDIA_ANALYSIS_FAILED: &str = "APP_MEDIA_ANALYSIS_FAILED";
pub const MEDIA_CAPTURE_FAILED: &str = "APP_MEDIA_CAPTURE_FAILED";
pub const JOB_FAILED: &str = "APP_JOB_FAILED";
pub const BROWSER_NOT_FOUND: &str = "APP_BROWSER_NOT_FOUND";
pub const BROWSER_OPEN: &str = "APP_BROWSER_OPEN";
pub const BROWSER_FAILED: &str = "APP_BROWSER_FAILED";
pub const SITE_REFUSED: &str = "APP_SITE_REFUSED";
pub const TOOL_UPDATE_FAILED: &str = "APP_TOOL_UPDATE_FAILED";

static URL_PATTERN: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"(?i)\bhttps?://[^\s\"']+"#).expect("valid URL pattern"));
static WINDOWS_PATH_PATTERN: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?i)(?:[a-z]:\\|\\\\)[^\s\"'<>|]+"#).expect("valid Windows path pattern")
});
static UNIX_PATH_PATTERN: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?i)(?:/users|/home|/tmp)/[^\s\"'<>]+"#).expect("valid Unix path pattern")
});
static SENSITIVE_OPTION_PATTERN: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r#"(?i)(--cookies(?:-from-browser)?|--cookie-store|--password|--username|--add-header)\s+(?:\"[^\"]*\"|'[^']*'|\S+)"#,
    )
    .expect("valid command option pattern")
});
static SENSITIVE_VALUE_PATTERN: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r#"(?i)\b(authorization|bearer|token|password|passwd|api[_-]?key|cookie)\b\s*[:=]\s*[^\s,;]+"#,
    )
    .expect("valid sensitive value pattern")
});

pub fn is_browser_auth_error(value: &str) -> bool {
    let normalized = value.to_ascii_lowercase();
    [
        "cookie",
        "cookies",
        "login required",
        "sign in",
        "not logged in",
        "authentication required",
        "unauthorized",
        "forbidden",
        "fresh account",
        "fresh login",
        "session expired",
        "csrf",
        "ttwid",
        "passport_csrf",
        "http error 401",
        "http error 403",
    ]
    .iter()
    .any(|marker| normalized.contains(marker))
}

pub fn public_code(value: &str, fallback: &str) -> String {
    for code in [
        BROWSER_NOT_FOUND,
        BROWSER_OPEN,
        BROWSER_FAILED,
        SITE_REFUSED,
        BROWSER_RELOGIN_REQUIRED,
        MEDIA_ANALYSIS_FAILED,
        MEDIA_CAPTURE_FAILED,
        JOB_FAILED,
    ] {
        if value.contains(code) {
            return code.to_string();
        }
    }
    if is_browser_auth_error(value) {
        BROWSER_RELOGIN_REQUIRED.to_string()
    } else {
        fallback.to_string()
    }
}

/// Explains why the sign-in window did not open. Only the helper's own code means that no browser
/// is installed; any other failure must not send the user off to install one.
pub fn browser_start_code(diagnostic: &str) -> &'static str {
    if diagnostic.contains(BROWSER_NOT_FOUND) {
        BROWSER_NOT_FOUND
    } else {
        BROWSER_FAILED
    }
}

pub fn redact_diagnostic(value: &str) -> String {
    let flattened = value.replace(['\r', '\n'], " ");
    let redacted = SENSITIVE_OPTION_PATTERN.replace_all(&flattened, "$1 [redacted]");
    let redacted = SENSITIVE_VALUE_PATTERN.replace_all(&redacted, "$1=[redacted]");
    let redacted = URL_PATTERN.replace_all(&redacted, "[link]");
    let redacted = WINDOWS_PATH_PATTERN.replace_all(&redacted, "[path]");
    let redacted = UNIX_PATH_PATTERN.replace_all(&redacted, "[path]");
    let compact = redacted.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.chars().count() <= 500 {
        compact
    } else {
        compact.chars().take(497).collect::<String>() + "..."
    }
}

pub fn sanitize_job_log(level: &str, value: &str) -> String {
    if matches!(level, "warn" | "error") && is_browser_auth_error(value) {
        return BROWSER_RELOGIN_REQUIRED.to_string();
    }
    if matches!(level, "warn" | "error") {
        redact_diagnostic(value)
    } else {
        value.trim().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_cookie_errors_to_relogin_code() {
        assert_eq!(
            public_code(
                r#"ERROR: cookie file C:\Users\person\cookies.txt is expired"#,
                MEDIA_ANALYSIS_FAILED,
            ),
            BROWSER_RELOGIN_REQUIRED
        );
        assert_eq!(
            public_code("HTTP Error 403: Forbidden", MEDIA_CAPTURE_FAILED),
            BROWSER_RELOGIN_REQUIRED
        );
    }

    #[test]
    fn redacts_sensitive_diagnostics() {
        let value = redact_diagnostic(
            r#"failed --cookies C:\Users\person\cookies.txt https://example.com/watch?token=secret Authorization: BearerSecret"#,
        );
        assert!(!value.contains("person"));
        assert!(!value.contains("example.com"));
        assert!(!value.contains("BearerSecret"));
        assert!(value.contains("[redacted]") || value.contains("[path]"));
    }

    #[test]
    fn reports_a_missing_browser_only_when_none_was_found() {
        assert_eq!(
            browser_start_code("APP_BROWSER_NOT_FOUND\n"),
            BROWSER_NOT_FOUND
        );
        for other in [
            "",
            "Error: EISDIR: lstat 'C:'",
            "cookies.mjs: cannot read cookie file",
        ] {
            assert_eq!(browser_start_code(other), BROWSER_FAILED);
        }
    }

    #[test]
    fn preserves_only_recognized_public_codes() {
        assert_eq!(
            public_code("internal parser details", JOB_FAILED),
            JOB_FAILED
        );
        assert_eq!(
            public_code("APP_BROWSER_NOT_FOUND", "fallback"),
            "APP_BROWSER_NOT_FOUND"
        );
    }
}
