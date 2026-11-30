import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import time
import unittest
from datetime import datetime, timedelta, timezone
from decimal import Decimal
from pathlib import Path

SKILL = Path(__file__).resolve().parents[1] / "plugin" / "skills" / "usage"
SCRIPT = SKILL / "scripts" / "usage.py"
SHIPPED_RATES = SKILL / "rates.json"

spec = importlib.util.spec_from_file_location("usage", SCRIPT)
usage = importlib.util.module_from_spec(spec)
spec.loader.exec_module(usage)

RATES = {
    "as_of": "2026-11-30",
    "source": "https://example.test/pricing",
    "web_search_per_1000": 10,
    "inference_geo_us_multiplier": Decimal("1.1"),
    "models": {
        "claude-opus-4": {"input": 15, "cache_write_5m": Decimal("18.75"), "cache_write_1h": 30,
                          "cache_read": Decimal("1.50"), "output": 75},
        "claude-opus-4-8": {"input": 5, "cache_write_5m": Decimal("6.25"), "cache_write_1h": 10,
                            "cache_read": Decimal("0.50"), "output": 25, "fast_multiplier": 2},
        "claude-haiku-4-5": {"input": 1, "cache_write_5m": Decimal("1.25"), "cache_write_1h": 2,
                             "cache_read": Decimal("0.10"), "output": 5},
        "claude-haiku-5-5": {"input": Decimal("0.10"), "cache_write_5m": Decimal("0.125"),
                             "cache_write_1h": Decimal("0.20"), "cache_read": Decimal("0.01"),
                             "output": Decimal("0.50"),
                             "long_prompt": {"over_tokens": 100000, "input": Decimal("0.50"),
                                             "cache_write_5m": Decimal("0.625"), "cache_write_1h": 1,
                                             "cache_read": Decimal("0.05"), "output": Decimal("2.50")}},
    },
}

M = 1_000_000


def entry(model="claude-opus-4-8", ts="2026-11-30T12:00:00.000Z", msg_id="msg_1", req_id="req_1",
          speed="standard", geo="global", web=0, **tokens):
    u = {
        "input_tokens": tokens.get("input", 0),
        "cache_creation_input_tokens": tokens.get("cache_write", 0),
        "cache_read_input_tokens": tokens.get("cache_read", 0),
        "output_tokens": tokens.get("output", 0),
        "server_tool_use": {"web_search_requests": web, "web_fetch_requests": 0},
        "inference_geo": geo,
        "speed": speed,
    }
    if "w5m" in tokens or "w1h" in tokens:
        u["cache_creation"] = {"ephemeral_5m_input_tokens": tokens.get("w5m", 0),
                               "ephemeral_1h_input_tokens": tokens.get("w1h", 0)}
        u["cache_creation_input_tokens"] = tokens.get("w5m", 0) + tokens.get("w1h", 0)
    return {"type": "assistant", "timestamp": ts, "requestId": req_id,
            "message": {"id": msg_id, "model": model, "usage": u}}


def write(root, rel, lines):
    path = Path(root) / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w") as f:
        for line in lines:
            f.write(line if isinstance(line, str) else json.dumps(line))
            f.write("\n")


def cost_of(rates=RATES, **kw):
    with tempfile.TemporaryDirectory() as root:
        write(root, "p/s.jsonl", [entry(**kw)])
        reqs, _ = usage.read_requests(root)
        return usage.request_cost(reqs[0], rates)


def use_tz(tz):
    old = os.environ.get("TZ")
    os.environ["TZ"] = tz
    time.tzset()

    def restore():
        if old is None:
            os.environ.pop("TZ", None)
        else:
            os.environ["TZ"] = old
        time.tzset()

    return restore


class ReadTest(unittest.TestCase):
    def test_one_response_written_several_times_counts_once(self):
        with tempfile.TemporaryDirectory() as root:
            line = entry(input=10, output=300)
            write(root, "p/s.jsonl", [line, line, line,
                                      entry(msg_id="msg_2", req_id="req_2", input=5, output=7)])
            reqs, malformed = usage.read_requests(root)
        self.assertEqual(len(reqs), 2)
        self.assertEqual(sum(r["output"] for r in reqs), 307)
        self.assertEqual(malformed, 0)

    def test_copies_that_differ_keep_the_most_output(self):
        with tempfile.TemporaryDirectory() as root:
            write(root, "p/s.jsonl", [entry(output=10), entry(output=300), entry(output=20)])
            reqs, _ = usage.read_requests(root)
        self.assertEqual([r["output"] for r in reqs], [300])

    def test_skips_lines_without_usage_synthetic_and_malformed(self):
        no_usage = {"type": "assistant", "timestamp": "2026-11-30T12:00:00Z",
                    "message": {"id": "m", "model": "claude-opus-4-8"}}
        with tempfile.TemporaryDirectory() as root:
            write(root, "p/s.jsonl", [
                no_usage,
                {"type": "user", "message": {"content": "hi"}},
                entry(model="<synthetic>", msg_id="syn", output=5),
                "{not json",
                '{"type": "assistant", "message": {"usage": ',
                entry(output=1),
            ])
            reqs, malformed = usage.read_requests(root)
        self.assertEqual(len(reqs), 1)
        self.assertEqual(malformed, 2)

    def test_reads_subagent_transcripts_in_subdirectories(self):
        with tempfile.TemporaryDirectory() as root:
            write(root, "p/s.jsonl", [entry(output=1)])
            write(root, "p/s/subagents/agent-1.jsonl", [entry(msg_id="m2", req_id="r2", output=2)])
            reqs, _ = usage.read_requests(root)
        self.assertEqual(sorted(r["output"] for r in reqs), [1, 2])
        self.assertEqual({r["project"] for r in reqs}, {"p"})

    def test_cache_writes_split_by_duration_or_all_5m(self):
        with tempfile.TemporaryDirectory() as root:
            write(root, "p/s.jsonl", [entry(w5m=3, w1h=7),
                                      entry(msg_id="m2", req_id="r2", cache_write=11)])
            reqs, _ = usage.read_requests(root)
        self.assertEqual([(r["cache_5m"], r["cache_1h"]) for r in reqs], [(3, 7), (11, 0)])


class CostTest(unittest.TestCase):
    def test_standard_rates(self):
        cost, warnings = cost_of(input=M, w5m=M, w1h=M, cache_read=M, output=M)
        self.assertEqual(cost, Decimal("5") + Decimal("6.25") + 10 + Decimal("0.50") + 25)
        self.assertEqual(warnings, [])

    def test_fast_doubles_every_token_rate(self):
        cost, _ = cost_of(speed="fast", input=M, output=M)
        self.assertEqual(cost, 2 * (5 + 25))

    def test_fast_without_multiplier_prices_standard_and_warns(self):
        cost, warnings = cost_of(model="claude-haiku-4-5", speed="fast", output=M)
        self.assertEqual(cost, 5)
        self.assertEqual(len(warnings), 1)
        self.assertIn("claude-haiku-4-5", warnings[0])

    def test_us_inference_geo_adds_ten_percent(self):
        cost, _ = cost_of(geo="us", input=M, output=M)
        self.assertEqual(cost, Decimal("33.0"))

    def test_web_search_ten_dollars_per_thousand(self):
        cost, _ = cost_of(web=3)
        self.assertEqual(cost, Decimal("0.03"))

    def test_haiku_5_5_long_prompt_tier(self):
        short, _ = cost_of(model="claude-haiku-5-5", input=50000, cache_read=50000, output=M)
        self.assertEqual(short, Decimal("0.005") + Decimal("0.0005") + Decimal("0.50"))
        long_, _ = cost_of(model="claude-haiku-5-5", input=50000, cache_read=50000, w5m=1, output=M)
        self.assertEqual(long_, Decimal("0.025") + Decimal("0.0025") + Decimal("0.000000625")
                         + Decimal("2.50"))

    def test_unknown_model_has_no_cost_and_a_warning(self):
        cost, warnings = cost_of(model="claude-nova-1", output=M)
        self.assertIsNone(cost)
        self.assertIn("claude-nova-1", warnings[0])


class MatchTest(unittest.TestCase):
    def test_longest_prefix_wins(self):
        models = RATES["models"]
        self.assertEqual(usage.match_model("claude-opus-4-8", models), "claude-opus-4-8")
        self.assertEqual(usage.match_model("claude-opus-4", models), "claude-opus-4")
        self.assertEqual(usage.match_model("claude-haiku-4-5-20251001", models), "claude-haiku-4-5")
        self.assertEqual(usage.match_model("claude-opus-4-20250514", models), "claude-opus-4")

    def test_a_newer_version_is_not_priced_as_an_older_one(self):
        self.assertIsNone(usage.match_model("claude-opus-4-9", RATES["models"]))

    def test_shipped_rates_fable_5_2(self):
        rates = usage.load_rates(SHIPPED_RATES)
        self.assertEqual(usage.match_model("claude-fable-5-2", rates["models"]), "claude-fable-5-2")
        self.assertEqual(usage.match_model("claude-fable-5", rates["models"]), "claude-fable-5")
        cost, _ = cost_of(rates=rates, model="claude-fable-5-2", input=M, w1h=M, cache_read=M,
                          output=M)
        self.assertEqual(cost, Decimal("64.20"))


class ReportTest(unittest.TestCase):
    def setUp(self):
        self.addCleanup(use_tz("UTC"))

    def report(self, lines, now, weeks=4, by="model", files=None):
        with tempfile.TemporaryDirectory() as root:
            write(root, "proj-a/s.jsonl", lines)
            for rel, more in (files or {}).items():
                write(root, rel, more)
            return usage.build_report(root, RATES, weeks, by, now)

    def test_iso_weeks_newest_first_current_partial(self):
        now = datetime(2026, 12, 2, 9, 0, tzinfo=timezone.utc)
        rep = self.report([
            entry(ts="2026-11-29T23:59:59Z", msg_id="a", output=1),
            entry(ts="2026-11-30T00:00:00Z", msg_id="b", output=2),
            entry(ts="2026-11-01T12:00:00Z", msg_id="c", output=4),
        ], now)
        self.assertEqual([w["week"] for w in rep["weeks"]],
                         ["2026-W49", "2026-W48", "2026-W47", "2026-W46"])
        self.assertEqual([w["partial"] for w in rep["weeks"]], [True, False, False, False])
        self.assertEqual(rep["weeks"][0]["start"], "2026-11-30")
        self.assertEqual(rep["weeks"][0]["total"]["output_tokens"], 2)
        self.assertEqual(rep["weeks"][1]["total"]["output_tokens"], 1)
        self.assertEqual(rep["total"]["output_tokens"], 3)

    def test_weeks_follow_the_local_time_zone(self):
        self.addCleanup(use_tz("America/New_York"))
        now = datetime(2026, 12, 2, 9, 0, tzinfo=timezone.utc)
        rep = self.report([entry(ts="2026-11-30T02:00:00Z", output=5)], now, weeks=2)
        self.assertEqual(rep["weeks"][0]["total"]["output_tokens"], 0)
        self.assertEqual(rep["weeks"][1]["total"]["output_tokens"], 5)

    def test_by_project(self):
        now = datetime(2026, 12, 2, tzinfo=timezone.utc)
        rep = self.report([entry(output=1)], now, by="project",
                          files={"proj-b/x/subagents/a.jsonl": [entry(msg_id="z", output=2)]})
        rows = {r["name"]: r["output_tokens"] for r in rep["weeks"][0]["rows"]}
        self.assertEqual(rows, {"proj-a": 1, "proj-b": 2})

    def test_unknown_model_makes_totals_a_lower_bound(self):
        now = datetime(2026, 12, 2, tzinfo=timezone.utc)
        rep = self.report([entry(output=M), entry(model="claude-nova-1", msg_id="n", output=M)], now)
        rows = {r["name"]: r for r in rep["weeks"][0]["rows"]}
        self.assertIsNone(rows["claude-nova-1"]["cost_usd"])
        self.assertEqual(rows["claude-nova-1"]["output_tokens"], M)
        self.assertEqual(rep["total"]["cost_usd"], 25)
        self.assertTrue(rep["total"]["cost_is_lower_bound"])
        self.assertTrue(any("claude-nova-1" in w for w in rep["warnings"]))


class CliTest(unittest.TestCase):
    def run_cli(self, *args):
        env = dict(os.environ, TZ="UTC")
        return subprocess.run([sys.executable, str(SCRIPT), *args], capture_output=True, text=True,
                              env=env)

    def test_no_transcripts(self):
        with tempfile.TemporaryDirectory() as root:
            out = self.run_cli("--root", root)
        self.assertEqual(out.returncode, 0)
        self.assertIn("No Claude Code transcripts", out.stdout)

    def test_none_in_range(self):
        with tempfile.TemporaryDirectory() as root:
            write(root, "p/s.jsonl", [entry(ts="2020-01-01T00:00:00Z", output=1)])
            out = self.run_cli("--root", root)
        self.assertEqual(out.returncode, 0)
        self.assertIn("No Claude Code usage", out.stdout)

    def test_text_and_json(self):
        ts = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.000Z")
        with tempfile.TemporaryDirectory() as root:
            write(root, "p/s.jsonl", [entry(model="claude-opus-4-8", ts=ts, input=1234567, output=M),
                                      "garbage"])
            text = self.run_cli("--root", root)
            js = self.run_cli("--root", root, "--json", "--weeks", "2")
        self.assertEqual(text.returncode, 0, text.stderr)
        self.assertIn("1,234,567", text.stdout)
        self.assertIn("$31.17", text.stdout)
        self.assertIn("so far", text.stdout)
        self.assertIn("not your bill", text.stdout)
        self.assertIn("1 malformed", text.stdout)
        data = json.loads(js.stdout)
        self.assertEqual(len(data["weeks"]), 2)
        self.assertEqual(data["rates_as_of"], "2026-11-30")
        self.assertIn("platform.claude.com", data["rates_source"])
        self.assertEqual(data["skipped_malformed_lines"], 1)
        self.assertAlmostEqual(data["total"]["cost_usd"], 31.172835)


if __name__ == "__main__":
    unittest.main()
