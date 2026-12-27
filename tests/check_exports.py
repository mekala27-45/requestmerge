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


def check_demo(rows, merged):
    """Verify both views against the actual fixture and release output."""
    html = Path("docs/index.html").read_text(encoding="utf-8")
    marker = '<script type="application/json" id="sample-data">'
    sample = json.loads(html.split(marker, 1)[1].split("</script>", 1)[0])
    assert sample["raw"] == [[r["id"], r["title"], int(r["votes"])] for r in rows]
    assert len(sample["clusters"]) == len(merged)
    by_id = {m["canonical_id"]: m for m in merged}
    assert set(by_id) == {card["canonical"] for card in sample["clusters"]}
    for card in sample["clusters"]:
        actual = by_id[card["canonical"]]
        assert sorted(card["members"]) == sorted(actual["member_ids"]), card["canonical"]
        assert card["votes"] == actual["votes"], card["canonical"]
        assert card["accounts"] == len(actual["accounts"]), card["canonical"]
        assert card["revenue"] == "${:,.0f}".format(actual["monthly_revenue"]), card["canonical"]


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
        if path.suffix == ".csv":
            check_demo(rows, merged)
        print(f"{path.name} reconciled {len(rows)} requests and {votes} votes.")
