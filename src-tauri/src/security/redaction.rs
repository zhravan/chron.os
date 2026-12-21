/// Redact common credential forms before text reaches application logs.
pub fn redact_sensitive_text(input: &str) -> String {
    let mut output = input.to_string();
    redact_marker(&mut output, "authorization:", true);
    for marker in [
        "access_token=", "refresh_token=", "client_secret=", "id_token=",
        "access_token:", "refresh_token:", "client_secret:", "id_token:",
        "\"access_token\":", "\"refresh_token\":", "\"client_secret\":", "\"id_token\":",
    ] {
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
        let mut value_start = start + marker.len();
        while output[value_start..].starts_with(char::is_whitespace) {
            value_start += output[value_start..].chars().next().unwrap().len_utf8();
        }

        // Preserve JSON string delimiters while masking only the secret value.
        let quoted = output[value_start..].starts_with('"');
        if quoted {
            value_start += 1;
        }
        let tail = &output[value_start..];
        let value_end = if quoted {
            tail.find('"').map(|offset| value_start + offset).unwrap_or(output.len())
        } else {
            tail.find(|character: char| {
                character == '\n' || character == '\r' || character == '&'
                    || character == ',' || (!allow_spaces && character.is_whitespace())
            }).map(|offset| value_start + offset).unwrap_or(output.len())
        };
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
        assert!(value.contains("scope=calendar"));
    }

    #[test]
    fn masks_json_and_colon_delimited_credentials() {
        let value = redact_sensitive_text(
            r#"{"access_token":"access-secret","refresh_token": "refresh-secret","client_secret":"client-secret","id_token":"id-secret"}"#,
        );
        for secret in ["access-secret", "refresh-secret", "client-secret", "id-secret"] {
            assert!(!value.contains(secret), "leaked {secret}: {value}");
        }
        assert!(value.contains(r#""access_token":"[REDACTED]""#));
        assert!(value.contains(r#""refresh_token": "[REDACTED]""#));
        assert!(value.contains(r#""client_secret":"[REDACTED]""#));
        assert!(value.contains(r#""id_token":"[REDACTED]""#));
    }

    #[test]
    fn preserves_non_secret_text() {
        assert_eq!(
            redact_sensitive_text("sync started for provider google"),
            "sync started for provider google"
        );
    }
}
