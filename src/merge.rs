//! Merging a cluster into one canonical request.
//!
//! Votes add up. Accounts deduplicate. Revenue counts once per
//! account at its largest stated value, because five requests from
//! one account are one account at risk, not five. Statuses resolve
//! to the furthest along, and any disagreement worth a human look
//! (shipped against open, declined against planned) is flagged
//! instead of averaged away.

use crate::cluster::{cluster, medoid, Clustering, Pair};
use crate::model::{Request, Status};
use crate::text::term_counts;
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Merged {
    pub canonical_id: String,
    pub title: String,
    pub summary: String,
    pub member_ids: Vec<String>,
    pub votes: u64,
    pub accounts: Vec<String>,
    pub segments: Vec<(String, usize)>,
    pub revenue: f64,
    pub status: Status,
    pub status_conflict: Option<String>,
    pub top_terms: Vec<String>,
    pub priority: f64,
    pub earliest: String,
    pub latest: String,
}

#[derive(Debug, Clone)]
pub struct Analysis {
    pub merged: Vec<Merged>,
    pub duplicate_pairs: Vec<Pair>,
    pub opposing_pairs: Vec<Pair>,
    pub total_requests: usize,
    pub total_votes: u64,
    pub redactions: usize,
    pub threshold: f64,
}

pub fn analyze(requests: &[Request], redactions: usize, threshold: f64) -> Analysis {
    let clustering: Clustering = cluster(requests, threshold);
    let mut merged: Vec<Merged> = clustering
        .groups
        .iter()
        .map(|group| merge_group(requests, group, &clustering.similarity))
        .collect();
    // Priority first: the merged list is a roadmap input, not a log.
    merged.sort_by(|a, b| {
        b.priority
            .partial_cmp(&a.priority)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.title.cmp(&b.title))
    });
    Analysis {
        total_requests: requests.len(),
        total_votes: requests.iter().map(|r| r.votes).sum(),
        merged,
        duplicate_pairs: clustering.duplicate_pairs,
        opposing_pairs: clustering.opposing_pairs,
        redactions,
        threshold,
    }
}

fn merge_group(requests: &[Request], group: &[usize], similarity: &[Vec<f64>]) -> Merged {
    let canonical = medoid(requests, group, similarity);
    let head = &requests[canonical];

    let votes: u64 = group.iter().map(|&i| requests[i].votes).sum();

    // Revenue once per account, largest stated value. Requests with
    // no account keep their own revenue; there is nothing to dedupe.
    let mut per_account: BTreeMap<String, f64> = BTreeMap::new();
    let mut anonymous_revenue = 0.0;
    for &i in group {
        let r = &requests[i];
        if r.account.is_empty() {
            anonymous_revenue += r.revenue;
        } else {
            let entry = per_account.entry(r.account.clone()).or_insert(0.0);
            if r.revenue > *entry {
                *entry = r.revenue;
            }
        }
    }
    let revenue: f64 = per_account.values().sum::<f64>() + anonymous_revenue;
    let accounts: Vec<String> = per_account.keys().cloned().collect();

    let mut segment_counts: BTreeMap<String, usize> = BTreeMap::new();
    for &i in group {
        *segment_counts.entry(requests[i].segment.clone()).or_insert(0) += 1;
    }
    let mut segments: Vec<(String, usize)> = segment_counts.into_iter().collect();
    segments.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let statuses: Vec<Status> = group.iter().map(|&i| requests[i].status).collect();
    let status = *statuses.iter().max().unwrap_or(&Status::Open);
    let status_conflict = status_conflict(&statuses);

    // Top terms across the cluster, weighted the same way as vectors.
    let mut terms: BTreeMap<String, f64> = BTreeMap::new();
    for &i in group {
        for (term, count) in term_counts(&requests[i].title, &requests[i].body) {
            *terms.entry(term).or_insert(0.0) += count;
        }
    }
    let mut ranked: Vec<(String, f64)> = terms.into_iter().collect();
    ranked.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });
    let top_terms: Vec<String> = ranked.into_iter().take(6).map(|(t, _)| t).collect();

    let dates: Vec<&str> = group
        .iter()
        .map(|&i| requests[i].created.as_str())
        .filter(|d| !d.is_empty())
        .collect();
    let earliest = dates.iter().min().map(|s| s.to_string()).unwrap_or_default();
    let latest = dates.iter().max().map(|s| s.to_string()).unwrap_or_default();

    // Priority blends demand breadth and money, both on log scales so
    // one whale account or one viral request cannot own the list.
    let priority = ((votes as f64) + 1.0).ln() * 10.0
        + (accounts.len() as f64) * 4.0
        + (revenue + 1.0).ln() * 3.0
        + (group.len() as f64) * 1.5;

    Merged {
        canonical_id: head.id.clone(),
        title: head.title.clone(),
        summary: summarize(requests, group, canonical),
        member_ids: group.iter().map(|&i| requests[i].id.clone()).collect(),
        votes,
        accounts,
        segments,
        revenue,
        status,
        status_conflict,
        top_terms,
        priority: (priority * 10.0).round() / 10.0,
        earliest,
        latest,
    }
}

fn status_conflict(statuses: &[Status]) -> Option<String> {
    let has = |s: Status| statuses.contains(&s);
    if has(Status::Declined) && (has(Status::Planned) || has(Status::InProgress) || has(Status::Shipped)) {
        return Some("declined alongside planned or shipped; needs a decision".to_string());
    }
    if has(Status::Shipped) && has(Status::Open) {
        return Some("shipped alongside still open duplicates; close or link them".to_string());
    }
    if has(Status::Declined) && has(Status::Open) {
        return Some("declined alongside open duplicates; close or link them".to_string());
    }
    None
}

/// Extractive summary: the canonical body, plus the most voted other
/// body when it adds a distinct angle. Nothing is invented.
fn summarize(requests: &[Request], group: &[usize], canonical: usize) -> String {
    let head = &requests[canonical];
    let mut parts: Vec<String> = Vec::new();
    if !head.body.is_empty() {
        parts.push(head.body.clone());
    }
    let mut others: Vec<usize> = group.iter().copied().filter(|&i| i != canonical).collect();
    others.sort_by(|a, b| requests[*b].votes.cmp(&requests[*a].votes));
    for i in others {
        let body = &requests[i].body;
        if body.is_empty() || parts.iter().any(|p| p == body) {
            continue;
        }
        parts.push(body.clone());
        break;
    }
    if parts.is_empty() {
        head.title.clone()
    } else {
        parts.join(" ")
    }
}
