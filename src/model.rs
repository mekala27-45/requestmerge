//! Request records and ingest from CSV or JSON exports.
//! Validation collects every problem at once and refuses the file
//! instead of silently dropping rows, because a dropped request is a
//! vote that never reaches the roadmap.

use crate::json::{parse as parse_json, Json};
use crate::redact::redact;

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: String,
    pub title: String,
    pub body: String,
    pub votes: u64,
    pub account: String,
    pub segment: String,
    /// Monthly revenue attached to the account, in dollars.
    pub revenue: f64,
    pub status: Status,
    pub created: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Declined,
    Open,
    Planned,
    InProgress,
    Shipped,
}

impl Status {
    pub fn parse(raw: &str) -> Option<Status> {
        match raw.trim().to_ascii_lowercase().replace(['-', ' '], "_").as_str() {
            "open" | "new" | "under_review" | "review" | "" => Some(Status::Open),
            "planned" | "accepted" | "backlog" => Some(Status::Planned),
            "in_progress" | "building" | "started" => Some(Status::InProgress),
            "shipped" | "done" | "complete" | "completed" | "released" => Some(Status::Shipped),
            "declined" | "rejected" | "wont_do" | "closed" => Some(Status::Declined),
            _ => None,
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Status::Declined => "declined",
            Status::Open => "open",
            Status::Planned => "planned",
            Status::InProgress => "in progress",
            Status::Shipped => "shipped",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Ingest {
    pub requests: Vec<Request>,
    pub redactions: usize,
}

fn clean(raw: &str, redactions: &mut usize) -> String {
    let (text, count) = redact(raw.trim());
    *redactions += count;
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

struct Raw {
    id: String,
    title: String,
    body: String,
    votes: String,
    account: String,
    segment: String,
    revenue: String,
    status: String,
    created: String,
}

fn validate(rows: Vec<Raw>) -> Result<Ingest, Vec<String>> {
    let mut problems = Vec::new();
    let mut requests = Vec::new();
    let mut redactions = 0usize;
    let mut seen: Vec<String> = Vec::new();
    if rows.is_empty() {
        problems.push("no requests found".to_string());
    }
    for (i, row) in rows.into_iter().enumerate() {
        let at = format!("row {}", i + 1);
        let id = row.id.trim().to_string();
        if id.is_empty() {
            problems.push(format!("{}: missing id", at));
        } else if seen.contains(&id) {
            problems.push(format!("{}: duplicate id '{}'", at, id));
        } else {
            seen.push(id.clone());
        }
        let title = clean(&row.title, &mut redactions);
        if title.is_empty() {
            problems.push(format!("{}: missing title", at));
        }
        let votes = if row.votes.trim().is_empty() {
            1
        } else {
            match row.votes.trim().parse::<i64>() {
                Ok(v) if v >= 0 => v as u64,
                _ => {
                    problems.push(format!("{}: votes '{}' is not a non-negative count", at, row.votes.trim()));
                    0
                }
            }
        };
        let revenue = if row.revenue.trim().is_empty() {
            0.0
        } else {
            let stripped: String = row
                .revenue
                .chars()
                .filter(|c| !matches!(c, '$' | ',' | ' '))
                .collect();
            match stripped.parse::<f64>() {
                Ok(v) if v >= 0.0 && v.is_finite() => v,
                _ => {
                    problems.push(format!("{}: revenue '{}' is not a non-negative amount", at, row.revenue.trim()));
                    0.0
                }
            }
        };
        let status = match Status::parse(&row.status) {
            Some(s) => s,
            None => {
                problems.push(format!("{}: unknown status '{}'", at, row.status.trim()));
                Status::Open
            }
        };
        let created = row.created.trim().to_string();
        if !created.is_empty() && !valid_date(&created) {
            problems.push(format!("{}: created '{}' is not a YYYY-MM-DD date", at, created));
        }
        requests.push(Request {
            id,
            title,
            body: clean(&row.body, &mut redactions),
            votes,
            account: clean(&row.account, &mut redactions),
            segment: {
                let s = row.segment.trim().to_ascii_lowercase();
                if s.is_empty() { "unknown".to_string() } else { s }
            },
            revenue,
            status,
            created,
        });
    }
    if problems.is_empty() {
        Ok(Ingest { requests, redactions })
    } else {
        Err(problems)
    }
}

fn valid_date(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    if parts.len() != 3 {
        return false;
    }
    let year: i64 = match parts[0].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    let month: u32 = match parts[1].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    let day: u32 = match parts[2].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    (2000..=2100).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day)
}

fn field<'a>(row: &'a [(String, String)], aliases: &[&str]) -> String {
    for alias in aliases {
        if let Some((_, v)) = row.iter().find(|(k, _)| k == alias) {
            return v.clone();
        }
    }
    String::new()
}

fn raw_from_pairs(row: &[(String, String)]) -> Raw {
    Raw {
        id: field(row, &["id", "request_id", "key"]),
        title: field(row, &["title", "name", "summary", "request"]),
        body: field(row, &["body", "description", "details", "text", "notes"]),
        votes: field(row, &["votes", "vote_count", "upvotes", "count"]),
        account: field(row, &["account", "company", "customer", "organization", "org"]),
        segment: field(row, &["segment", "tier", "plan", "size"]),
        revenue: field(row, &["revenue", "mrr", "arr", "monthly_revenue", "value"]),
        status: field(row, &["status", "state"]),
        created: field(row, &["created", "created_at", "date", "submitted"]),
    }
}

pub fn ingest_json(input: &str) -> Result<Ingest, Vec<String>> {
    let value = parse_json(input).map_err(|e| vec![format!("invalid JSON: {}", e)])?;
    let items: &[Json] = match &value {
        Json::Arr(a) => a,
        Json::Obj(_) => match value.get("requests").and_then(|v| v.as_arr()) {
            Some(a) => a,
            None => return Err(vec!["JSON object must hold a 'requests' array".to_string()]),
        },
        _ => return Err(vec!["JSON input must be an array of requests".to_string()]),
    };
    let mut problems = Vec::new();
    let mut rows = Vec::new();
    for (i, item) in items.iter().enumerate() {
        match item {
            Json::Obj(pairs) => {
                let flat: Vec<(String, String)> = pairs
                    .iter()
                    .map(|(k, v)| {
                        let text = match v {
                            Json::Str(s) => s.clone(),
                            Json::Num(n) => crate::json::fmt_num(*n),
                            Json::Bool(b) => b.to_string(),
                            _ => String::new(),
                        };
                        (k.to_ascii_lowercase().replace(' ', "_"), text)
                    })
                    .collect();
                rows.push(raw_from_pairs(&flat));
            }
            _ => problems.push(format!("row {}: request must be an object", i + 1)),
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    validate(rows)
}

/// CSV with quoted fields, escaped quotes, and embedded newlines.
/// The delimiter is sniffed from the header line: comma, tab,
/// semicolon, or pipe, whichever appears most outside quotes.
pub fn ingest_csv(input: &str) -> Result<Ingest, Vec<String>> {
    if input.trim().is_empty() {
        return Err(vec!["empty input".to_string()]);
    }
    if input.contains('\0') {
        return Err(vec!["input looks binary".to_string()]);
    }
    let delimiter = sniff_delimiter(input);
    let table = parse_delimited(input, delimiter)?;
    if table.is_empty() {
        return Err(vec!["no header row found".to_string()]);
    }
    let header: Vec<String> = table[0]
        .iter()
        .map(|h| h.trim().to_ascii_lowercase().replace(' ', "_"))
        .collect();
    let mut problems = Vec::new();
    if !header.iter().any(|h| ["id", "request_id", "key"].contains(&h.as_str())) {
        problems.push("header has no id column".to_string());
    }
    if !header.iter().any(|h| ["title", "name", "summary", "request"].contains(&h.as_str())) {
        problems.push("header has no title column".to_string());
    }
    let mut rows = Vec::new();
    for (i, cells) in table.iter().skip(1).enumerate() {
        if cells.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        if cells.len() != header.len() {
            problems.push(format!(
                "row {}: {} cells against {} header columns",
                i + 2,
                cells.len(),
                header.len()
            ));
            continue;
        }
        let pairs: Vec<(String, String)> =
            header.iter().cloned().zip(cells.iter().cloned()).collect();
        rows.push(raw_from_pairs(&pairs));
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    validate(rows)
}

fn sniff_delimiter(input: &str) -> char {
    let first = input.lines().next().unwrap_or("");
    let mut best = ',';
    let mut best_count = 0usize;
    for cand in [',', '\t', ';', '|'] {
        let count = first.chars().filter(|c| *c == cand).count();
        if count > best_count {
            best_count = count;
            best = cand;
        }
    }
    best
}

fn parse_delimited(input: &str, delimiter: char) -> Result<Vec<Vec<String>>, Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut chars = input.chars().peekable();
    let mut in_quotes = false;
    let mut line = 1usize;
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cell.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                if c == '\n' {
                    line += 1;
                }
                cell.push(c);
            }
        } else if c == '"' && cell.is_empty() {
            in_quotes = true;
        } else if c == delimiter {
            row.push(std::mem::take(&mut cell));
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut cell));
            rows.push(std::mem::take(&mut row));
            line += 1;
        } else {
            cell.push(c);
        }
    }
    if in_quotes {
        return Err(vec![format!("unterminated quoted field near line {}", line)]);
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    Ok(rows)
}

pub fn ingest(input: &str) -> Result<Ingest, Vec<String>> {
    let trimmed = input.trim_start();
    if trimmed.starts_with('[') || trimmed.starts_with('{') {
        ingest_json(input)
    } else {
        ingest_csv(input)
    }
}
