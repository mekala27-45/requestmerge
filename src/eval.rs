//! Labeled evaluation gates over the planted sample. Every gate
//! states an exact expectation, so a clustering change that quietly
//! merges the wrong requests fails here before it ships.

use crate::cluster::DEFAULT_THRESHOLD;
use crate::merge::analyze;
use crate::model::{ingest, ingest_csv, ingest_json, Status};
use crate::report::{html_report, json_report, markdown_report};
use crate::sample::{SAMPLE_CSV, SAMPLE_JSON};

pub struct Gate {
    pub name: &'static str,
    pub passed: bool,
    pub detail: String,
}

fn gate(name: &'static str, passed: bool, detail: String) -> Gate {
    Gate { name, passed, detail }
}

fn members(analysis: &crate::merge::Analysis, canonical_hint: &str) -> Vec<String> {
    analysis
        .merged
        .iter()
        .find(|m| m.member_ids.iter().any(|id| id == canonical_hint))
        .map(|m| m.member_ids.clone())
        .unwrap_or_default()
}

pub fn run_eval() -> Vec<Gate> {
    let mut gates = Vec::new();
    let ingested = ingest_csv(SAMPLE_CSV).expect("sample csv parses");
    let analysis = analyze(&ingested.requests, ingested.redactions, DEFAULT_THRESHOLD);

    gates.push(gate(
        "sample ingests fully",
        analysis.total_requests == 18 && analysis.total_votes == 505,
        format!("{} requests, {} votes", analysis.total_requests, analysis.total_votes),
    ));
    gates.push(gate(
        "dark mode cluster exact",
        members(&analysis, "R01") == vec!["R01", "R02", "R03", "R04"],
        format!("{:?}", members(&analysis, "R01")),
    ));
    gates.push(gate(
        "csv export cluster exact",
        members(&analysis, "R05") == vec!["R05", "R06", "R07"],
        format!("{:?}", members(&analysis, "R05")),
    ));
    gates.push(gate(
        "sso cluster exact",
        members(&analysis, "R08") == vec!["R08", "R09", "R10"],
        format!("{:?}", members(&analysis, "R08")),
    ));
    gates.push(gate(
        "offline cluster exact",
        members(&analysis, "R11") == vec!["R11", "R12", "R13"],
        format!("{:?}", members(&analysis, "R11")),
    ));
    gates.push(gate(
        "slack cluster exact",
        members(&analysis, "R14") == vec!["R14", "R15"],
        format!("{:?}", members(&analysis, "R14")),
    ));
    gates.push(gate(
        "opposing request stays separate",
        members(&analysis, "R16") == vec!["R16"]
            && analysis
                .opposing_pairs
                .iter()
                .any(|p| p.a == "R16" || p.b == "R16"),
        format!("{:?}, {} opposing pairs", members(&analysis, "R16"), analysis.opposing_pairs.len()),
    ));
    gates.push(gate(
        "singletons stay single",
        members(&analysis, "R17") == vec!["R17"] && members(&analysis, "R18") == vec!["R18"],
        format!("{:?} {:?}", members(&analysis, "R17"), members(&analysis, "R18")),
    ));
    gates.push(gate(
        "canonical count exact",
        analysis.merged.len() == 8,
        format!("{} canonical requests", analysis.merged.len()),
    ));

    let dark = analysis.merged.iter().find(|m| m.member_ids.contains(&"R01".to_string()));
    gates.push(gate(
        "votes roll up",
        dark.map(|m| m.votes) == Some(104),
        format!("{:?}", dark.map(|m| m.votes)),
    ));
    gates.push(gate(
        "revenue counts once per account",
        dark.map(|m| m.revenue) == Some(5340.0) && dark.map(|m| m.accounts.len()) == Some(3),
        format!(
            "revenue {:?} across {:?} accounts",
            dark.map(|m| m.revenue),
            dark.map(|m| m.accounts.len())
        ),
    ));

    let csv_cluster = analysis.merged.iter().find(|m| m.member_ids.contains(&"R05".to_string()));
    gates.push(gate(
        "shipped against open flags a conflict",
        csv_cluster.map(|m| m.status) == Some(Status::Shipped)
            && csv_cluster.and_then(|m| m.status_conflict.as_ref()).is_some(),
        format!("{:?}", csv_cluster.and_then(|m| m.status_conflict.clone())),
    ));

    gates.push(gate(
        "planted email redacted everywhere",
        ingested.redactions >= 1
            && !markdown_report(&analysis).contains("dana@")
            && !html_report(&analysis).contains("dana@")
            && !json_report(&analysis).contains("dana@"),
        format!("{} redactions", ingested.redactions),
    ));

    // Priority order: SSO carries the most votes and enterprise
    // revenue, so it should lead the merged list.
    gates.push(gate(
        "priority puts sso first",
        analysis
            .merged
            .first()
            .map(|m| m.member_ids.contains(&"R08".to_string()))
            .unwrap_or(false),
        format!(
            "first is {:?}",
            analysis.merged.first().map(|m| m.title.clone())
        ),
    ));

    // Determinism: same input, byte identical JSON.
    let again = analyze(&ingested.requests, ingested.redactions, DEFAULT_THRESHOLD);
    gates.push(gate(
        "deterministic output",
        json_report(&analysis) == json_report(&again),
        "two runs compared".to_string(),
    ));

    // JSON ingest path with the same clustering rules.
    let json_ingest = ingest_json(SAMPLE_JSON).expect("sample json parses");
    let json_analysis = analyze(&json_ingest.requests, json_ingest.redactions, DEFAULT_THRESHOLD);
    gates.push(gate(
        "json ingest clusters",
        json_analysis.merged.len() == 2
            && members(&json_analysis, "J01") == vec!["J01", "J02"],
        format!("{} canonical", json_analysis.merged.len()),
    ));

    // Refusals list every problem.
    let bad = "id,title,votes,status,created\n\
               X1,,3,open,2026-01-01\n\
               X1,Duplicate id,-2,mystery,not-a-date\n\
               X2,Bad revenue,1,open,2026-01-02\n";
    let refused = ingest(bad);
    gates.push(gate(
        "invalid rows refused with all problems",
        refused
            .as_ref()
            .err()
            .map(|p| p.len() >= 4)
            .unwrap_or(false),
        format!("{:?}", refused.err()),
    ));
    gates.push(gate(
        "empty input refused",
        ingest("").is_err() && ingest("[]").is_err(),
        "empty csv and empty json array".to_string(),
    ));
    gates.push(gate(
        "ragged csv refused",
        ingest_csv("id,title\nA1,One,extra\n").is_err(),
        "three cells against two headers".to_string(),
    ));

    // A stricter threshold can only split clusters, never merge more.
    let strict = analyze(&ingested.requests, ingested.redactions, 0.9);
    gates.push(gate(
        "higher threshold splits",
        strict.merged.len() >= analysis.merged.len(),
        format!("{} canonical at 0.90", strict.merged.len()),
    ));

    gates
}
