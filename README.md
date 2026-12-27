# requestmerge

Feature request deduplication in Rust. It reads a feedback export
(CSV or JSON), clusters near duplicate requests by TF-IDF cosine
similarity, and folds each cluster into one canonical request with
votes, accounts, segments, and revenue rolled up, a plain language
summary, status conflict flags, and a priority score for roadmap
review.

Live demo: https://mekala27-45.github.io/requestmerge/

## Why this exists

Feedback boards fill up with the same ask written ten ways. Votes
split across duplicates, so the real demand for a feature reads as
ten small requests instead of one large one. Revenue splits the
same way, and five requests from one account can look like five
accounts at risk. requestmerge puts the duplicates back together
before anyone ranks the roadmap, and it shows its work: every
canonical request lists its members, the duplicate pairs carry
their similarity scores, and disagreements stay visible instead of
being merged away.

## How merging works

1. Ingest validates the whole file and refuses it with every
   problem listed: duplicate ids, missing titles, negative votes or
   revenue, unknown statuses, malformed dates, ragged CSV rows.
   Nothing is dropped quietly, because a dropped request is a vote
   that never reaches the roadmap.
2. Redaction runs at ingest. Emails, phone numbers, card numbers
   that pass the Luhn checksum, secret shaped tokens, and links are
   replaced before clustering or export, and only the count is
   reported.
3. Text normalization drops stopwords, stems lightly, and maps the
   synonyms product teams actually swap: SAML and login to SSO,
   download to export, spreadsheet to CSV, night to dark, phone and
   iOS to mobile. Title terms weigh three times body terms.
4. TF-IDF vectors with sublinear term frequency, cosine similarity
   for every pair, union-find over pairs at or above the threshold
   (0.32 by default).
5. Opposing requests never merge. A negated ask such as "remove
   dark mode" reads almost identical to "dark mode", so direction
   is checked separately and near misses are reported as opposing
   pairs for the product review.
6. The canonical request is the cluster medoid, the member most
   similar to the rest, with votes and id as tie breakers. The
   summary is extractive: the canonical body plus the most voted
   other body when it adds a distinct angle. Nothing is invented.
7. Rollup rules: votes add up, accounts deduplicate, revenue
   counts once per account at its largest stated value, segments
   count requests, status resolves to the furthest along.
8. Status conflicts are flagged, not averaged: declined alongside
   planned or shipped, shipped alongside still open duplicates,
   declined alongside open duplicates.
9. Priority blends log votes, account count, log revenue, and
   cluster size, so one whale account or one viral request cannot
   own the list.

Output is deterministic: the same export produces byte identical
reports.

## Input format

CSV with a header row (comma, tab, semicolon, or pipe, sniffed
from the header) or JSON, either an array of request objects or an
object with a `requests` array. Column names accept common aliases:

| Field | Aliases |
| --- | --- |
| id | request_id, key |
| title | name, summary, request |
| body | description, details, text, notes |
| votes | vote_count, upvotes, count |
| account | company, customer, organization, org |
| segment | tier, plan, size |
| revenue | mrr, arr, monthly_revenue, value |
| status | state |
| created | created_at, date, submitted |

Statuses normalize to open, planned, in progress, shipped, or
declined, with common spellings accepted (done, released, backlog,
wont_do, and similar). Revenue accepts dollar signs and commas.
Only id and title are required; votes default to 1.

## Usage

```sh
cargo run -- demo
cargo run -- eval
cargo run -- analyze --input examples/requests.csv
cargo run -- analyze --input examples/requests.json --format markdown
cargo run -- analyze --input requests.csv --threshold 0.4 --out reports
```

`--out` writes merged.md, merged.html, and merged.json. Exit codes:
0 ok, 1 evaluation failure, 2 refused input or bad flags.

Demo result on the planted sample: 18 requests merged into 8
canonical requests, 10 duplicates folded, 505 votes. SSO leads at
123 votes across 3 accounts and $12,900 monthly revenue. Dark mode
folds 4 requests and 104 votes, with revenue counted once for the
account that asked twice. The CSV export cluster is flagged
because one member shipped while duplicates stayed open. "Remove
dark mode" stays separate and is reported as opposing the dark
mode cluster at up to 0.52 similarity.

## Evaluation

`cargo run -- eval` runs 20 labeled gates over the planted sample:
exact cluster membership for all five duplicate clusters, the
opposing request kept apart, singletons left alone, vote and
revenue rollup exact, status conflict flagged, planted email
redacted in every export format, priority order, determinism, JSON
ingest, refusal cases, and threshold behavior.

`cargo test` adds integration tests for ingest aliases, delimiters,
redaction, normalization, negation, rollup rules, and HTML
escaping, plus property tests over seeded random request sets
checking partition completeness, vote conservation, revenue
dedupe bounds, determinism, and threshold monotonicity.

## Architecture

Standard library only, zero external crates. The JSON and CSV
parsers, TF-IDF vectors, and clustering are hand built so the
binary builds offline and behaves identically everywhere.

- `src/model.rs` ingest and validation for CSV and JSON
- `src/redact.rs` contact and secret redaction at ingest
- `src/text.rs` token normalization, synonyms, negation
- `src/cluster.rs` TF-IDF, cosine, union-find, medoid
- `src/merge.rs` canonical merge, rollup, conflicts, priority
- `src/report.rs` text, Markdown, HTML, and JSON reports
- `src/eval.rs` labeled evaluation gates
- `src/sample.rs` planted sample export

See ARCHITECTURE.md for decisions and tradeoffs.

## Limits

- Similarity is lexical. Two requests for the same feature in
  completely different words will not cluster; the synonym map
  covers common product vocabulary, not paraphrase.
- Pairwise comparison is quadratic. Exports in the tens of
  thousands still run in seconds, but a million row board would
  want blocking by rare terms first.
- Negation detection is a word list. Sarcasm and indirect phrasing
  slip through, which is why opposing pairs are surfaced for a
  human instead of decided silently.
- Revenue is taken as stated per account. If two exports disagree
  about an account, the largest value wins and the disagreement is
  not flagged yet.

## Roadmap

- Blocking by rare terms for very large exports
- Must-link and cannot-link overrides from a review file
- Revenue disagreement flags per account
- Trend view: cluster vote growth between two dated exports
