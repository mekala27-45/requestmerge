use requestmerge::merge::analyze;
use requestmerge::model::{Request, Status};
use requestmerge::report::json_report;

// Small deterministic generator: seeded xorshift, no external crates.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[(self.next() % items.len() as u64) as usize]
    }
}

const TOPICS: &[(&str, &str)] = &[
    ("Dark mode", "dark theme dashboard night toggle"),
    ("CSV export", "export reports csv download data"),
    ("SSO login", "saml sso enterprise login policy"),
    ("Offline mobile", "mobile offline sync phone notes"),
    ("Slack alerts", "slack notifications alerts failures"),
    ("Audit log", "audit history admin actions compliance"),
];

fn random_requests(seed: u64, count: usize) -> Vec<Request> {
    let mut rng = Rng(seed | 1);
    (0..count)
        .map(|i| {
            let (title, body) = TOPICS[(rng.next() % TOPICS.len() as u64) as usize];
            Request {
                id: format!("R{:03}", i),
                title: title.to_string(),
                body: body.to_string(),
                votes: rng.next() % 50,
                account: rng.pick(&["Acme", "Globex", "Hooli", ""]).to_string(),
                segment: rng.pick(&["enterprise", "smb", "mid-market"]).to_string(),
                revenue: (rng.next() % 40) as f64 * 100.0,
                status: [Status::Open, Status::Planned, Status::Shipped, Status::Declined]
                    [(rng.next() % 4) as usize],
                created: "2026-10-01".to_string(),
            }
        })
        .collect()
}

#[test]
fn partition_votes_and_revenue_invariants() {
    for seed in 1..=40u64 {
        let requests = random_requests(seed * 7919, 30);
        let analysis = analyze(&requests, 0, 0.32);

        // Every request lands in exactly one canonical cluster.
        let mut ids: Vec<String> =
            analysis.merged.iter().flat_map(|m| m.member_ids.clone()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), requests.len(), "seed {}", seed);

        // Votes are conserved through merging.
        let merged_votes: u64 = analysis.merged.iter().map(|m| m.votes).sum();
        assert_eq!(merged_votes, analysis.total_votes, "seed {}", seed);

        // Deduped revenue never exceeds the raw sum.
        let raw: f64 = requests.iter().map(|r| r.revenue).sum();
        let rolled: f64 = analysis.merged.iter().map(|m| m.revenue).sum();
        assert!(rolled <= raw + 1e-9, "seed {} {} > {}", seed, rolled, raw);

        // Canonical title always comes from a member.
        for merged in &analysis.merged {
            assert!(requests.iter().any(|r| r.title == merged.title));
            assert!(merged.member_ids.contains(&merged.canonical_id));
        }
    }
}

#[test]
fn deterministic_and_threshold_monotonic() {
    for seed in 1..=20u64 {
        let requests = random_requests(seed * 104729, 24);
        let first = analyze(&requests, 0, 0.32);
        let second = analyze(&requests, 0, 0.32);
        assert_eq!(json_report(&first), json_report(&second), "seed {}", seed);

        // Lowering the threshold can only merge more.
        let loose = analyze(&requests, 0, 0.1);
        let strict = analyze(&requests, 0, 0.8);
        assert!(loose.merged.len() <= first.merged.len(), "seed {}", seed);
        assert!(first.merged.len() <= strict.merged.len(), "seed {}", seed);
    }
}
