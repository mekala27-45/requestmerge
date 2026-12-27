//! Text, Markdown, HTML, and JSON reports from one analysis.
//! HTML escapes every request field and ships no scripts.

use crate::json::Json;
use crate::merge::{Analysis, Merged};

pub fn money(value: f64) -> String {
    let whole = value.round() as i64;
    let digits = whole.abs().to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("${}", grouped)
}

pub fn duplicates_folded(analysis: &Analysis) -> usize {
    analysis.total_requests - analysis.merged.len()
}

pub fn text_report(analysis: &Analysis) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{} requests merged into {} canonical requests ({} duplicates folded, {} votes, {} redactions, threshold {:.2})\n\n",
        analysis.total_requests,
        analysis.merged.len(),
        duplicates_folded(analysis),
        analysis.total_votes,
        analysis.redactions,
        analysis.threshold
    ));
    for (i, m) in analysis.merged.iter().enumerate() {
        out.push_str(&format!(
            "{}. {} [{}]\n   {} votes, {} accounts, {} monthly revenue, status {}, priority {:.1}\n   members: {}\n",
            i + 1,
            m.title,
            m.canonical_id,
            m.votes,
            m.accounts.len(),
            money(m.revenue),
            m.status.name(),
            m.priority,
            m.member_ids.join(", ")
        ));
        if let Some(conflict) = &m.status_conflict {
            out.push_str(&format!("   status conflict: {}\n", conflict));
        }
        out.push_str(&format!("   {}\n", m.summary));
    }
    if !analysis.opposing_pairs.is_empty() {
        out.push_str("\nOpposing pairs kept apart:\n");
        for pair in &analysis.opposing_pairs {
            out.push_str(&format!(
                "  {} vs {} (similarity {:.2})\n",
                pair.a, pair.b, pair.similarity
            ));
        }
    }
    out
}

pub fn markdown_report(analysis: &Analysis) -> String {
    let mut out = String::new();
    out.push_str("# Merged feature requests\n\n");
    out.push_str(&format!(
        "{} requests merged into {} canonical requests. {} duplicates folded. {} total votes. {} redactions at ingest. Similarity threshold {:.2}.\n\n",
        analysis.total_requests,
        analysis.merged.len(),
        duplicates_folded(analysis),
        analysis.total_votes,
        analysis.redactions,
        analysis.threshold
    ));
    out.push_str("| Priority | Request | Votes | Accounts | Monthly revenue | Status | Members |\n");
    out.push_str("| --- | --- | ---: | ---: | ---: | --- | --- |\n");
    for m in &analysis.merged {
        out.push_str(&format!(
            "| {:.1} | {} | {} | {} | {} | {} | {} |\n",
            m.priority,
            m.title.replace('|', "\\|"),
            m.votes,
            m.accounts.len(),
            money(m.revenue),
            m.status.name(),
            m.member_ids.join(", ")
        ));
    }
    out.push('\n');
    for m in &analysis.merged {
        out.push_str(&format!("## {}\n\n", m.title));
        out.push_str(&format!("{}\n\n", m.summary));
        out.push_str(&format!(
            "- Canonical request: {}\n- Merged members: {}\n- Votes: {}\n- Accounts: {}\n- Segments: {}\n- Monthly revenue represented: {}\n- Status: {}\n- Top terms: {}\n",
            m.canonical_id,
            m.member_ids.join(", "),
            m.votes,
            if m.accounts.is_empty() { "none named".to_string() } else { m.accounts.join(", ") },
            m.segments
                .iter()
                .map(|(s, c)| format!("{} ({})", s, c))
                .collect::<Vec<_>>()
                .join(", "),
            money(m.revenue),
            m.status.name(),
            m.top_terms.join(", ")
        ));
        if let Some(conflict) = &m.status_conflict {
            out.push_str(&format!("- Status conflict: {}\n", conflict));
        }
        out.push('\n');
    }
    if !analysis.duplicate_pairs.is_empty() {
        out.push_str("## Duplicate pairs\n\n");
        for pair in &analysis.duplicate_pairs {
            out.push_str(&format!("- {} and {} at {:.2} similarity\n", pair.a, pair.b, pair.similarity));
        }
        out.push('\n');
    }
    if !analysis.opposing_pairs.is_empty() {
        out.push_str("## Opposing pairs kept apart\n\n");
        out.push_str("These read alike but ask for opposite things, so they were not merged.\n\n");
        for pair in &analysis.opposing_pairs {
            out.push_str(&format!("- {} against {} at {:.2} similarity\n", pair.a, pair.b, pair.similarity));
        }
    }
    out
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn html_report(analysis: &Analysis) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str("<title>Merged feature requests</title>\n<style>\n");
    out.push_str("body{font-family:system-ui,sans-serif;margin:2rem auto;max-width:56rem;padding:0 1rem;color:#1c2430;background:#f7f8fb}h1{font-size:1.6rem}.card{background:#fff;border:1px solid #dde3ec;border-radius:12px;padding:1rem 1.25rem;margin:1rem 0}.meta{color:#5a6a7f;font-size:.9rem}.conflict{color:#9a3412;font-weight:600}.chip{display:inline-block;background:#eef2ff;border-radius:999px;padding:.1rem .6rem;margin:.1rem;font-size:.8rem}\n");
    out.push_str("</style>\n</head>\n<body>\n<h1>Merged feature requests</h1>\n");
    out.push_str(&format!(
        "<p class=\"meta\">{} requests merged into {} canonical requests. {} duplicates folded. {} votes.</p>\n",
        analysis.total_requests,
        analysis.merged.len(),
        duplicates_folded(analysis),
        analysis.total_votes
    ));
    for m in &analysis.merged {
        out.push_str("<section class=\"card\">\n");
        out.push_str(&format!("<h2>{}</h2>\n", esc(&m.title)));
        out.push_str(&format!("<p>{}</p>\n", esc(&m.summary)));
        out.push_str(&format!(
            "<p class=\"meta\">{} votes, {} accounts, {} monthly revenue, status {}, priority {:.1}. Members: {}.</p>\n",
            m.votes,
            m.accounts.len(),
            money(m.revenue),
            m.status.name(),
            m.priority,
            esc(&m.member_ids.join(", "))
        ));
        if let Some(conflict) = &m.status_conflict {
            out.push_str(&format!("<p class=\"conflict\">Status conflict: {}</p>\n", esc(conflict)));
        }
        for term in &m.top_terms {
            out.push_str(&format!("<span class=\"chip\">{}</span>", esc(term)));
        }
        out.push_str("\n</section>\n");
    }
    out.push_str("</body>\n</html>\n");
    out
}

fn merged_json(m: &Merged) -> Json {
    Json::Obj(vec![
        ("canonical_id".into(), Json::Str(m.canonical_id.clone())),
        ("title".into(), Json::Str(m.title.clone())),
        ("summary".into(), Json::Str(m.summary.clone())),
        (
            "member_ids".into(),
            Json::Arr(m.member_ids.iter().map(|id| Json::Str(id.clone())).collect()),
        ),
        ("votes".into(), Json::Num(m.votes as f64)),
        (
            "accounts".into(),
            Json::Arr(m.accounts.iter().map(|a| Json::Str(a.clone())).collect()),
        ),
        (
            "segments".into(),
            Json::Arr(
                m.segments
                    .iter()
                    .map(|(s, c)| {
                        Json::Obj(vec![
                            ("segment".into(), Json::Str(s.clone())),
                            ("requests".into(), Json::Num(*c as f64)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("monthly_revenue".into(), Json::Num(m.revenue)),
        ("status".into(), Json::Str(m.status.name().to_string())),
        (
            "status_conflict".into(),
            match &m.status_conflict {
                Some(c) => Json::Str(c.clone()),
                None => Json::Null,
            },
        ),
        (
            "top_terms".into(),
            Json::Arr(m.top_terms.iter().map(|t| Json::Str(t.clone())).collect()),
        ),
        ("priority".into(), Json::Num(m.priority)),
        ("earliest".into(), Json::Str(m.earliest.clone())),
        ("latest".into(), Json::Str(m.latest.clone())),
    ])
}

pub fn json_report(analysis: &Analysis) -> String {
    let pairs = |list: &[crate::cluster::Pair]| {
        Json::Arr(
            list.iter()
                .map(|p| {
                    Json::Obj(vec![
                        ("a".into(), Json::Str(p.a.clone())),
                        ("b".into(), Json::Str(p.b.clone())),
                        ("similarity".into(), Json::Num((p.similarity * 1000.0).round() / 1000.0)),
                    ])
                })
                .collect(),
        )
    };
    Json::Obj(vec![
        ("total_requests".into(), Json::Num(analysis.total_requests as f64)),
        ("canonical_requests".into(), Json::Num(analysis.merged.len() as f64)),
        ("duplicates_folded".into(), Json::Num(duplicates_folded(analysis) as f64)),
        ("total_votes".into(), Json::Num(analysis.total_votes as f64)),
        ("redactions".into(), Json::Num(analysis.redactions as f64)),
        ("threshold".into(), Json::Num(analysis.threshold)),
        (
            "merged".into(),
            Json::Arr(analysis.merged.iter().map(merged_json).collect()),
        ),
        ("duplicate_pairs".into(), pairs(&analysis.duplicate_pairs)),
        ("opposing_pairs".into(), pairs(&analysis.opposing_pairs)),
    ])
    .render()
}
