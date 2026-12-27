use requestmerge::cluster::{cluster, cosine, tfidf_vectors, DEFAULT_THRESHOLD};
use requestmerge::merge::analyze;
use requestmerge::model::{ingest, ingest_csv, ingest_json, Request, Status};
use requestmerge::redact::redact;
use requestmerge::report::{html_report, json_report, markdown_report};
use requestmerge::sample::{SAMPLE_CSV, SAMPLE_JSON};
use requestmerge::text::{has_negation, tokens};

fn request(id: &str, title: &str, body: &str) -> Request {
    Request {
        id: id.to_string(),
        title: title.to_string(),
        body: body.to_string(),
        votes: 1,
        account: String::new(),
        segment: "unknown".to_string(),
        revenue: 0.0,
        status: Status::Open,
        created: String::new(),
    }
}

#[test]
fn csv_aliases_and_quoted_fields() {
    let csv = "request_id,name,description,upvotes,company,tier,mrr,state,date\n\
               A1,\"Export, please\",\"Needs \"\"full\"\" export\",7,Acme,enterprise,\"$1,200\",planned,2026-01-05\n";
    let ingested = ingest_csv(csv).expect("aliases parse");
    assert_eq!(ingested.requests[0].title, "Export, please");
    assert_eq!(ingested.requests[0].votes, 7);
    assert_eq!(ingested.requests[0].revenue, 1200.0);
    assert_eq!(ingested.requests[0].status, Status::Planned);
}

#[test]
fn tsv_and_semicolon_delimiters() {
    let tsv = "id\ttitle\tvotes\nA1\tDark mode\t3\n";
    assert_eq!(ingest_csv(tsv).unwrap().requests.len(), 1);
    let semi = "id;title;votes\nA1;Dark mode;3\n";
    assert_eq!(ingest_csv(semi).unwrap().requests.len(), 1);
}

#[test]
fn json_array_and_wrapper() {
    assert_eq!(ingest_json(SAMPLE_JSON).unwrap().requests.len(), 3);
    let array = r#"[{"id":"A1","title":"Dark mode","votes":2}]"#;
    assert_eq!(ingest(array).unwrap().requests[0].votes, 2);
}

#[test]
fn validation_lists_every_problem() {
    let csv = "id,title,votes,revenue,status,created\n\
               ,,-1,-5,weird,2026-13-40\n";
    let problems = ingest_csv(csv).unwrap_err();
    assert!(problems.len() >= 6, "{:?}", problems);
}

#[test]
fn missing_header_columns_refused() {
    assert!(ingest_csv("foo,bar\n1,2\n").is_err());
}

#[test]
fn redaction_covers_contacts_and_secrets() {
    let (text, count) = redact(
        "mail dana@example.com or call 415-555-0132 token ghp_1234567890abcdef card 4111-1111-1111-1111 see https://example.com/x",
    );
    assert_eq!(count, 5);
    assert!(!text.contains("dana@"));
    assert!(!text.contains("4111"));
    assert!(text.contains("[email]") && text.contains("[secret]"));
}

#[test]
fn order_numbers_survive_redaction() {
    let (text, count) = redact("order 1234567890123 shipped");
    assert_eq!(count, 0);
    assert!(text.contains("1234567890123"));
}

#[test]
fn token_normalization() {
    let toks = tokens("Adding SAML login and downloading spreadsheets");
    assert!(toks.contains(&"sso".to_string()));
    assert!(toks.contains(&"export".to_string()));
    assert!(toks.contains(&"csv".to_string()));
}

#[test]
fn negation_detection() {
    assert!(has_negation("Remove dark mode", ""));
    assert!(has_negation("Turn off alerts", ""));
    assert!(!has_negation("Dark mode", "for night work"));
}

#[test]
fn identical_requests_merge() {
    let requests = vec![
        request("A", "Dark mode", "dark theme for dashboard"),
        request("B", "Dark mode", "dark theme for dashboard"),
        request("C", "CSV export", "export reports to csv"),
    ];
    let clustering = cluster(&requests, DEFAULT_THRESHOLD);
    assert_eq!(clustering.groups.len(), 2);
    let vectors = tfidf_vectors(&requests);
    assert!((cosine(&vectors[0], &vectors[1]) - 1.0).abs() < 1e-9);
}

#[test]
fn opposing_requests_never_merge() {
    let requests = vec![
        request("A", "Dark mode", "dark theme dashboard night"),
        request("B", "Remove dark mode", "remove dark theme dashboard"),
    ];
    let clustering = cluster(&requests, 0.1);
    assert_eq!(clustering.groups.len(), 2);
    assert_eq!(clustering.opposing_pairs.len(), 1);
}

#[test]
fn revenue_dedupes_per_account() {
    let mut a = request("A", "Dark mode", "dark theme");
    a.account = "Acme".into();
    a.revenue = 1000.0;
    let mut b = request("B", "Dark theme", "dark mode");
    b.account = "Acme".into();
    b.revenue = 1500.0;
    let analysis = analyze(&[a, b], 0, DEFAULT_THRESHOLD);
    assert_eq!(analysis.merged.len(), 1);
    assert_eq!(analysis.merged[0].revenue, 1500.0);
    assert_eq!(analysis.merged[0].accounts.len(), 1);
}

#[test]
fn declined_against_planned_conflicts() {
    let mut a = request("A", "Dark mode", "dark theme");
    a.status = Status::Declined;
    let mut b = request("B", "Dark theme", "dark mode");
    b.status = Status::Planned;
    let analysis = analyze(&[a, b], 0, DEFAULT_THRESHOLD);
    assert!(analysis.merged[0].status_conflict.is_some());
    assert_eq!(analysis.merged[0].status, Status::Planned);
}

#[test]
fn reports_escape_html() {
    let requests = vec![request("A", "<script>alert(1)</script>", "body & soul")];
    let analysis = analyze(&requests, 0, DEFAULT_THRESHOLD);
    let html = html_report(&analysis);
    assert!(!html.contains("<script>alert"));
    assert!(html.contains("&lt;script&gt;"));
    assert!(markdown_report(&analysis).contains("Merged feature requests"));
    assert!(json_report(&analysis).contains("\"canonical_requests\": 1"));
}

#[test]
fn sample_partition_is_complete() {
    let ingested = ingest_csv(SAMPLE_CSV).unwrap();
    let analysis = analyze(&ingested.requests, ingested.redactions, DEFAULT_THRESHOLD);
    let mut ids: Vec<String> =
        analysis.merged.iter().flat_map(|m| m.member_ids.clone()).collect();
    ids.sort();
    assert_eq!(ids.len(), 18);
    ids.dedup();
    assert_eq!(ids.len(), 18);
    let votes: u64 = analysis.merged.iter().map(|m| m.votes).sum();
    assert_eq!(votes, analysis.total_votes);
}
