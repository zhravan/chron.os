/// Redact common credential forms before text reaches application logs.
pub fn redact_sensitive_text(input: &str) -> String {
    let mut output = input.to_string();
    redact_marker(&mut output, "authorization:", true);
    for marker in ["access_token=", "refresh_token=", "client_secret=", "id_token="] {
        redact_marker(&mut output, marker, false);
    }
    redact_marker(&mut output, "bearer ", false);
    output
}

fn redact_marker(output: &mut String, marker: &str, allow_spaces: bool) {
    let mut cursor = 0;
    loop {
        let lower = output.to_ascii_lowercase();
        let Some(relative) = lower.get(cursor..).and_then(|tail| tail.find(marker)) else {
            break;
        };
        let start = cursor + relative;
        let value_start = start + marker.len();
        let tail = &output[value_start..];
        let value_end = tail.find(|character: char| {
            character == '\n' || character == '\r' || character == '&'
                || character == ',' || (!allow_spaces && character.is_whitespace())
        }).map(|offset| value_start + offset).unwrap_or(output.len());
        output.replace_range(value_start..value_end, "[REDACTED]");
        cursor = value_start + "[REDACTED]".len();
        if cursor >= output.len() { break; }
    }
}

#[cfg(test)]
mod tests {
    use super::redact_sensitive_text;

    #[test]
    fn masks_common_token_patterns() {
        let value = redact_sensitive_text(
            "Authorization: Bearer abc123\nrefresh_token=refresh123&scope=calendar",
        );
        assert!(!value.contains("abc123"));
        assert!(!value.contains("refresh123"));
        assert!(value.contains("[REDACTED]"));
    }

    #[test]
    fn preserves_non_secret_text() {
        assert_eq!(
            redact_sensitive_text("sync started for provider google"),
            "sync started for provider google"
        );
    }
}
