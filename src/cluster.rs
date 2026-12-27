//! TF-IDF cosine clustering with union-find over duplicate pairs.
//!
//! A pair merges when cosine similarity clears the threshold and the
//! two requests do not disagree in direction. A negated request
//! ("remove dark mode") never merges into the positive cluster; the
//! near miss is reported as an opposing pair instead, because that
//! disagreement is exactly what a product review needs to see.

use crate::model::Request;
use crate::text::{has_negation, term_counts};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Pair {
    pub a: String,
    pub b: String,
    pub similarity: f64,
}

#[derive(Debug, Clone)]
pub struct Clustering {
    /// Member indexes per cluster, each sorted, clusters in the order
    /// of their first member so output is stable.
    pub groups: Vec<Vec<usize>>,
    pub duplicate_pairs: Vec<Pair>,
    pub opposing_pairs: Vec<Pair>,
    /// Full similarity matrix, kept for medoid and summary work.
    pub similarity: Vec<Vec<f64>>,
}

pub const DEFAULT_THRESHOLD: f64 = 0.32;

pub fn tfidf_vectors(requests: &[Request]) -> Vec<BTreeMap<String, f64>> {
    let docs: Vec<BTreeMap<String, f64>> =
        requests.iter().map(|r| term_counts(&r.title, &r.body)).collect();
    let n = docs.len() as f64;
    let mut df: BTreeMap<String, usize> = BTreeMap::new();
    for doc in &docs {
        for term in doc.keys() {
            *df.entry(term.clone()).or_insert(0) += 1;
        }
    }
    docs.iter()
        .map(|doc| {
            let mut vec: BTreeMap<String, f64> = BTreeMap::new();
            for (term, count) in doc {
                let idf = ((n + 1.0) / (*df.get(term).unwrap_or(&0) as f64 + 1.0)).ln() + 1.0;
                // Sublinear term frequency: the tenth repeat of a word
                // says little more than the second.
                vec.insert(term.clone(), (1.0 + count.ln()) * idf);
            }
            let norm: f64 = vec.values().map(|v| v * v).sum::<f64>().sqrt();
            if norm > 0.0 {
                for v in vec.values_mut() {
                    *v /= norm;
                }
            }
            vec
        })
        .collect()
}

pub fn cosine(a: &BTreeMap<String, f64>, b: &BTreeMap<String, f64>) -> f64 {
    // Iterate the smaller side.
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    small
        .iter()
        .filter_map(|(term, va)| large.get(term).map(|vb| va * vb))
        .sum()
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        UnionFind { parent: (0..n).collect() }
    }
    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }
    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            // Smaller root wins so grouping is deterministic.
            if ra < rb {
                self.parent[rb] = ra;
            } else {
                self.parent[ra] = rb;
            }
        }
    }
}

pub fn cluster(requests: &[Request], threshold: f64) -> Clustering {
    let vectors = tfidf_vectors(requests);
    let n = requests.len();
    let negated: Vec<bool> =
        requests.iter().map(|r| has_negation(&r.title, &r.body)).collect();
    let mut similarity = vec![vec![0.0; n]; n];
    let mut uf = UnionFind::new(n);
    let mut duplicate_pairs = Vec::new();
    let mut opposing_pairs = Vec::new();
    for i in 0..n {
        similarity[i][i] = 1.0;
        for j in (i + 1)..n {
            let sim = cosine(&vectors[i], &vectors[j]);
            similarity[i][j] = sim;
            similarity[j][i] = sim;
            if sim >= threshold {
                let pair = Pair {
                    a: requests[i].id.clone(),
                    b: requests[j].id.clone(),
                    similarity: sim,
                };
                if negated[i] != negated[j] {
                    opposing_pairs.push(pair);
                } else {
                    uf.union(i, j);
                    duplicate_pairs.push(pair);
                }
            }
        }
    }
    duplicate_pairs.sort_by(|x, y| {
        y.similarity.partial_cmp(&x.similarity).unwrap_or(std::cmp::Ordering::Equal)
    });
    opposing_pairs.sort_by(|x, y| {
        y.similarity.partial_cmp(&x.similarity).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut by_root: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..n {
        let root = uf.find(i);
        by_root.entry(root).or_default().push(i);
    }
    let mut groups: Vec<Vec<usize>> = by_root.into_values().collect();
    for group in &mut groups {
        group.sort_unstable();
    }
    groups.sort_by_key(|g| g.first().copied().unwrap_or(usize::MAX));
    Clustering { groups, duplicate_pairs, opposing_pairs, similarity }
}

/// The member most similar to the rest of the cluster. Ties break on
/// votes, then on id, so the canonical request is stable across runs.
pub fn medoid(requests: &[Request], group: &[usize], similarity: &[Vec<f64>]) -> usize {
    let mut best = group[0];
    let mut best_score = f64::MIN;
    for &i in group {
        let score: f64 = group
            .iter()
            .filter(|&&j| j != i)
            .map(|&j| similarity[i][j])
            .sum();
        let better = score > best_score + 1e-9
            || ((score - best_score).abs() <= 1e-9
                && (requests[i].votes > requests[best].votes
                    || (requests[i].votes == requests[best].votes
                        && requests[i].id < requests[best].id)));
        if better {
            best = i;
            best_score = score;
        }
    }
    best
}
