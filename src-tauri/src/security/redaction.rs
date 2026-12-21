/// Redact common credential forms before text reaches application logs.
pub fn redact_sensitive_text(input: &str) -> String {
    let mut output = input.to_string();
    redact_marker(&mut output, "authorization:", true);
    for marker in ["access_token=", "refresh_token=", "client_secret=", "id_token=",
        "access_token:", "refresh_token:", "client_secret:", "id_token="] {
        redact_marker(&mut output, marker, false);
    }
    for key in ["access_token", "refresh_token", "client_secret", "id_token"] {
        redact_json_key(&mut output, key);
    }
    redact_marker(&mut output, "bearer ", false);
    output
}

fn redact_json_key(output: &mut String, key: &str) {
    let marker = format!("\"{key}\"");
    let mut cursor = 0;
    loop {
        let lower = output.to_ascii_lowercase();
        let Some(relative) = lower.get(cursor..).and_then(|tail| tail.find(&marker)) else { break };
        let start = cursor + relative;
        let mut value_start = start + marker.len();
        skip_inline_whitespace(output, &mut value_start);
        if !output[value_start..].starts_with(':') {
            cursor = value_start;
            continue;
        }
        value_start += 1;
        skip_inline_whitespace(output, &mut value_start);
        cursor = redact_value(output, value_start, false);
        if cursor >= output.len() { break; }
    }
}

fn skip_inline_whitespace(output: &str, cursor: &mut usize) {
    while *cursor < output.len() {
        let character = output[*cursor..].chars().next().unwrap();
        if !character.is_whitespace() || character == '\n' || character == '\r' { break; }
        *cursor += character.len_utf8();
    }
}

fn redact_marker(output: &mut String, marker: &str, allow_spaces: bool) {
    let mut cursor = 0;
    loop {
        let lower = output.to_ascii_lowercase();
        let Some(relative) = lower.get(cursor..).and_then(|tail| tail.find(marker)) else { break };
        let start = cursor + relative;
        let mut value_start = start + marker.len();
        skip_inline_whitespace(output, &mut value_start);
        cursor = redact_value(output, value_start, allow_spaces);
        if cursor >= output.len() { break; }
    }
}

fn redact_value(output: &mut String, value_start: usize, allow_spaces: bool) -> usize {
    let quoted = output[value_start..].starts_with('"');
    let content_start = if quoted { value_start + 1 } else { value_start };
    let tail = &output[content_start..];
    let value_end = if quoted {
        let mut escaped = false;
        let mut closing = None;
        for (offset, character) in tail.char_indices() {
            if escaped { escaped = false; continue; }
            if character == '\\' { escaped = true; continue; }
            if character == '"' { closing = Some(offset); break; }
        }
        closing.map(|offset| content_start + offset).unwrap_or(output.len())
    } else {
        tail.find(|character: char| {
            character == '\n' || character == '\r' || character == '&'
                || character == ',' || (!allow_spaces && character.is_whitespace())
        }).map(|offset| content_start + offset).unwrap_or(output.len())
    };
    output.replace_range(content_start..value_end, "[REDACTED]");
    content_start + "[REDACTED]".len()
}

#[cfg(test)]
mod tests {
    use super::redact_sensitive_text;

    #[test]
    fn masks_common_token_patterns() {
        let value = redact_sensitive_text("Authorization: Bearer abc123\nrefresh_token=refresh123&scope=calendar");
        assert!(!value.contains("abc123"));
        assert!(!value.contains("refresh123"));
        assert!(value.contains("[REDACTED]"));
        assert!(value.contains("scope=calendar"));
    }

    #[test]
    fn masks_json_credentials_with_spacing_and_escaped_quotes() {
        let value = redact_sensitive_text(r#"{"access_token" : "access\"-secret","refresh_token": "refresh-secret","client_secret":"client-secret","id_token":"id-secret"}"#);
        for secret in ["access\\"-secret", "refresh-secret", "client-secret", "id-secret"] {
            assert!(!value.contains(secret), "leaked {secret}: {value}");
        }
        assert!(value.contains(r#""access_token" : "[REDACTED]""#));
    }

    #[test]
    fn does_not_redact_the_next_line_after_an_empty_authorization_header() {
        let value = redact_sensitive_text("Authorization:\nstatus=ok\nrefresh_token=secret");
        assert!(value.contains("status=ok"));
        assert!(!value.contains("secret"));
    }

    #[test]
    fn preserves_non_secret_text() {
        assert_eq!(redact_sensitive_text("sync started for provider google"), "sync started for provider google");
    }
}
