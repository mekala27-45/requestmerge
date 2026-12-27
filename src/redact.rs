//! Redaction runs at ingest, before clustering or export, so a
//! contact detail pasted into a request body never reaches a report.
//! Counts are reported, values never are.

/// Returns the redacted text and how many values were removed.
pub fn redact(input: &str) -> (String, usize) {
    let mut count = 0usize;
    let mut out: Vec<String> = Vec::new();
    for token in input.split_whitespace() {
        let trimmed = token.trim_matches(|c: char| matches!(c, ',' | ';' | '(' | ')' | '<' | '>'));
        if is_email(trimmed) {
            count += 1;
            out.push(token.replace(trimmed, "[email]"));
        } else if is_secret(trimmed) {
            count += 1;
            out.push(token.replace(trimmed, "[secret]"));
        } else if is_card(trimmed) {
            count += 1;
            out.push(token.replace(trimmed, "[card]"));
        } else if is_phone(trimmed) {
            count += 1;
            out.push(token.replace(trimmed, "[phone]"));
        } else if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            count += 1;
            out.push(token.replace(trimmed, "[link]"));
        } else {
            out.push(token.to_string());
        }
    }
    (out.join(" "), count)
}

fn is_email(token: &str) -> bool {
    let mut parts = token.split('@');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(local), Some(domain), None) => {
            !local.is_empty()
                && domain.contains('.')
                && domain.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
                && local.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
        }
        _ => false,
    }
}

fn is_secret(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    let prefixes = ["sk-", "ghp_", "gho_", "xoxb-", "xoxp-", "akia", "bearer"];
    if prefixes.iter().any(|p| lower.starts_with(p)) && token.len() >= 12 {
        return true;
    }
    // Long mixed alphanumeric runs read as keys, not words.
    token.len() >= 32
        && token.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        && token.chars().any(|c| c.is_ascii_digit())
        && token.chars().any(|c| c.is_ascii_alphabetic())
}

fn digits_only(token: &str) -> String {
    token.chars().filter(|c| c.is_ascii_digit()).collect()
}

fn is_card(token: &str) -> bool {
    let digits = digits_only(token);
    if digits.len() < 13 || digits.len() > 19 {
        return false;
    }
    if !token.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return false;
    }
    // Luhn checksum, so order numbers survive and cards do not.
    let mut sum = 0u32;
    for (i, c) in digits.chars().rev().enumerate() {
        let mut d = c.to_digit(10).unwrap_or(0);
        if i % 2 == 1 {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        sum += d;
    }
    sum % 10 == 0
}

fn is_phone(token: &str) -> bool {
    if !token.chars().all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | '(' | ')')) {
        return false;
    }
    let digits = digits_only(token);
    (10..=15).contains(&digits.len()) && token.chars().any(|c| matches!(c, '-' | '.' | '(' | '+'))
}
