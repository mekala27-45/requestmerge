//! Token normalization for similarity: stopwords out, light stemming,
//! and a small synonym map for the words product teams actually swap.
//! Negation is tracked separately because "add dark mode" and
//! "remove dark mode" are near identical text asking for opposite
//! things, and merging them would bury the disagreement.

use std::collections::BTreeMap;

const STOPWORDS: &[&str] = &[
    "a", "an", "the", "and", "or", "to", "of", "for", "in", "on", "with", "we", "i", "our",
    "us", "it", "is", "are", "be", "can", "could", "would", "should", "please", "add", "adding",
    "support", "allow", "allows", "let", "lets", "want", "wants", "need", "needs", "like",
    "when", "so", "that", "this", "from", "into", "as", "at", "by", "have", "has", "able",
    "ability", "option", "feature", "request", "users", "user", "team", "teams", "really",
    "very", "just", "also", "more", "way", "make", "makes", "get", "getting", "use", "using",
    "currently", "today", "single", "there", "their", "they", "them", "my", "me", "do", "does", "not",
    "no", "without", "via", "per", "each", "all", "any", "other", "than", "then", "if",
];

const NEGATIONS: &[&str] = &[
    "remove", "removing", "disable", "disabling", "drop", "dropping", "kill", "stop",
    "stopping", "delete", "deleting", "turn off", "get rid", "revert", "undo", "hide",
    "hiding", "block", "blocking", "prevent",
];

fn synonym(token: &str) -> &str {
    match token {
        "saml" | "oidc" | "oauth" => "sso",
        "signin" | "login" | "logon" | "sign" => "sso",
        "download" | "downloading" => "export",
        "spreadsheet" | "spreadsheets" => "csv",
        "night" => "dark",
        "theme" | "themes" => "mode",
        "alert" | "alerts" | "notification" | "notifications" | "notify" => "alert",
        "phone" | "ios" | "android" => "mobile",
        "speed" | "faster" | "slow" | "performance" => "performance",
        "searching" => "search",
        "filtering" => "filter",
        "sorting" => "sort",
        "scheduling" | "schedule" => "schedule",
        "recurring" => "schedule",
        "permission" | "permissions" | "roles" | "role" => "permission",
        "audit" | "history" | "activity" => "audit",
        "offline" => "offline",
        "sync" | "syncing" => "sync",
        other => other,
    }
}

fn stem(token: &str) -> String {
    let mut t = token.to_string();
    for suffix in ["ing", "edly", "edly", "ed", "es", "s"] {
        if t.len() > suffix.len() + 3 && t.ends_with(suffix) {
            t.truncate(t.len() - suffix.len());
            break;
        }
    }
    // Undouble a trailing consonant left by stemming: "stopp" -> "stop".
    let bytes: Vec<char> = t.chars().collect();
    if bytes.len() > 4 {
        let n = bytes.len();
        if bytes[n - 1] == bytes[n - 2] && !"aeiou".contains(bytes[n - 1]) {
            t.truncate(t.len() - bytes[n - 1].len_utf8());
        }
    }
    t
}

/// Normalized content tokens, order preserved, duplicates kept so
/// term frequency means something.
pub fn tokens(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    let mut out = Vec::new();
    for raw in lower.split(|c: char| !c.is_ascii_alphanumeric()) {
        if raw.len() < 2 || STOPWORDS.contains(&raw) {
            continue;
        }
        let mapped = synonym(raw);
        if STOPWORDS.contains(&mapped) {
            continue;
        }
        out.push(stem(mapped));
    }
    out
}

pub fn has_negation(title: &str, body: &str) -> bool {
    let hay = format!("{} {}", title.to_ascii_lowercase(), body.to_ascii_lowercase());
    NEGATIONS.iter().any(|n| {
        if n.contains(' ') {
            hay.contains(n)
        } else {
            hay.split(|c: char| !c.is_ascii_alphanumeric())
                .any(|w| w == *n)
        }
    })
}

/// Weighted term counts: title terms count three times body terms,
/// because the title is what the requester thought the ask was.
pub fn term_counts(title: &str, body: &str) -> BTreeMap<String, f64> {
    let mut counts: BTreeMap<String, f64> = BTreeMap::new();
    for token in tokens(title) {
        *counts.entry(token).or_insert(0.0) += 3.0;
    }
    for token in tokens(body) {
        *counts.entry(token).or_insert(0.0) += 1.0;
    }
    counts
}
