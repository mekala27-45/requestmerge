"""Check the released CLI as a downstream consumer, using only the standard library."""
import csv
import json
import subprocess
import tempfile
from collections import Counter
from pathlib import Path


def read_requests(path):
    with path.open(encoding="utf-8", newline="") as sample:
        if path.suffix == ".csv":
            return list(csv.DictReader(sample))
        return json.load(sample)["requests"]


def run(*args):
    return subprocess.run(
        ["target/release/requestmerge", "analyze", *args],
        capture_output=True, check=True,
    ).stdout


for path in (Path("examples/requests.csv"), Path("examples/requests.json")):
    rows = read_requests(path)
    ids = Counter(row["id"] for row in rows)
    votes = sum(int(row["votes"]) for row in rows)
    with tempfile.TemporaryDirectory() as directory:
        output = Path(directory)
        run("--input", path, "--out", output)
        for fmt in ("json", "html", "md"):
            first = (output / ("merged." + fmt)).read_bytes()
            assert first and first == run("--input", path, "--format", fmt), fmt
        report = json.loads((output / "merged.json").read_bytes())
        merged = report["merged"]
        assert report["total_requests"] == len(rows)
        assert report["canonical_requests"] == len(merged)
        assert report["duplicates_folded"] == len(rows) - len(merged)
        assert report["total_votes"] == votes == sum(m["votes"] for m in merged)
        assert Counter(i for m in merged for i in m["member_ids"]) == ids
        print(f"{path.name} reconciled {len(rows)} requests and {votes} votes.")
