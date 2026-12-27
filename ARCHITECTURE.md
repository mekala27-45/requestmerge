# Architecture notes

## Decisions

**Lexical similarity over embeddings.** TF-IDF cosine is
deterministic, explainable pair by pair, and runs offline with no
model download. A product manager disputing a merge can be shown
the shared terms and the score. The cost is paraphrase blindness,
accepted and documented; the synonym map covers the vocabulary
swaps that show up in real feedback exports.

**Union-find over centroid clustering.** Duplicate chains are real:
request A matches B, B matches C, A and C barely overlap. Union-find
folds the chain into one canonical request, which matches how a
human triaging a board would merge them. The risk is a bridge
request chaining two distinct features together; the threshold and
the duplicate pair list keep that visible and tunable.

**Direction checked separately from similarity.** Negation flips
meaning while barely moving the vector. Merging "remove dark mode"
into "dark mode" would inflate the feature it opposes, so negated
requests never merge across direction and the near miss is reported
as an opposing pair.

**Revenue once per account.** The same account asking five times
is one account at risk. Counting its revenue five times would rank
features by which account complains loudest in duplicate. Largest
stated value wins because exports often carry stale smaller
figures alongside current ones.

**Refuse, never drop.** Ingest collects every validation problem
and refuses the file. Silently skipping malformed rows would skew
vote totals in ways nobody can audit later.

**Redact at ingest.** Contact details pasted into request bodies
are removed before clustering, summaries, or exports exist, so no
downstream format can leak them. Only the count survives.

**Extractive summaries.** The canonical summary quotes member
bodies instead of generating new text. Every sentence in a report
traces back to a request someone actually wrote.

## Invariants

- Every request lands in exactly one canonical cluster.
- Merged votes sum to total votes.
- Rolled up revenue never exceeds the raw revenue sum.
- Same input produces byte identical reports.
- Lowering the threshold never increases the canonical count.
- A negated request never shares a cluster with a positive twin.

Property tests check these over seeded random request sets, and
evaluation gates check exact cluster membership on the planted
sample.
