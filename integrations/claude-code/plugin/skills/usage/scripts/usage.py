"""Weekly token usage from Claude Code's local transcripts, priced at Anthropic's API list rates."""

import argparse
import json
import os
import re
import sys
from datetime import datetime, timedelta
from decimal import Decimal
from pathlib import Path

TOKEN_CLASSES = ("input", "cache_5m", "cache_1h", "cache_read", "output")
RATE_KEYS = {"input": "input", "cache_5m": "cache_write_5m", "cache_1h": "cache_write_1h",
             "cache_read": "cache_read", "output": "output"}
MILLION = Decimal(1_000_000)
DATE_SUFFIX = re.compile(r"[-@]\d{8}")


def load_rates(path):
    with open(path) as f:
        return json.load(f, parse_float=Decimal)


def match_model(model, models):
    """The longest rate key that is the model id itself or the id without a date suffix.

    A bare prefix is not enough: claude-opus-4 would otherwise price an unknown claude-opus-4-9."""
    best = None
    for key in models:
        if model == key or (model.startswith(key) and DATE_SUFFIX.fullmatch(model[len(key):])):
            if best is None or len(key) > len(best):
                best = key
    return best


def read_requests(root):
    """One dict per API response; Claude Code writes a response once per content block."""
    by_key = {}
    malformed = 0
    root = Path(root)
    for path in sorted(root.rglob("*.jsonl")):
        project = path.relative_to(root).parts[0] if path.parent != root else ""
        with open(path, encoding="utf-8", errors="replace") as f:
            for n, line in enumerate(f):
                if not line.strip():
                    continue
                try:
                    rec = json.loads(line)
                except ValueError:
                    malformed += 1
                    continue
                if not isinstance(rec, dict) or rec.get("type") != "assistant":
                    continue
                msg = rec.get("message")
                if not isinstance(msg, dict) or not isinstance(msg.get("usage"), dict):
                    continue
                model = msg.get("model") or "unknown"
                if model == "<synthetic>":
                    continue
                try:
                    when = datetime.fromisoformat(rec["timestamp"].replace("Z", "+00:00"))
                    req = to_request(msg["usage"], model, project, when)
                except (KeyError, AttributeError, TypeError, ValueError):
                    malformed += 1
                    continue
                key = (msg.get("id"), rec.get("requestId"))
                if key == (None, None):
                    key = (str(path), n)
                old = by_key.get(key)
                if old is None or req["output"] > old["output"]:
                    by_key[key] = req
    return list(by_key.values()), malformed


def to_request(u, model, project, when):
    split = u.get("cache_creation")
    if isinstance(split, dict):
        cache_5m = int(split.get("ephemeral_5m_input_tokens") or 0)
        cache_1h = int(split.get("ephemeral_1h_input_tokens") or 0)
    else:
        cache_5m = int(u.get("cache_creation_input_tokens") or 0)
        cache_1h = 0
    tools = u.get("server_tool_use") or {}
    return {
        "model": model,
        "project": project,
        "when": when,
        "input": int(u.get("input_tokens") or 0),
        "cache_5m": cache_5m,
        "cache_1h": cache_1h,
        "cache_read": int(u.get("cache_read_input_tokens") or 0),
        "output": int(u.get("output_tokens") or 0),
        "web_search": int(tools.get("web_search_requests") or 0),
        "speed": u.get("speed"),
        "geo": u.get("inference_geo"),
    }


def request_cost(req, rates):
    """(cost in USD as a Decimal, or None for a model without a rate; warnings)."""
    key = match_model(req["model"], rates["models"])
    if key is None:
        return None, ["no rate for model %s: its tokens are counted, its cost is not" % req["model"]]
    table = rates["models"][key]
    warnings = []
    prompt = req["input"] + req["cache_read"] + req["cache_5m"] + req["cache_1h"]
    long_prompt = table.get("long_prompt")
    if long_prompt and prompt > long_prompt["over_tokens"]:
        table = long_prompt
    multiplier = Decimal(1)
    if req["speed"] == "fast":
        if "fast_multiplier" in rates["models"][key]:
            multiplier *= rates["models"][key]["fast_multiplier"]
        else:
            warnings.append("%s ran in fast mode, which has no rate here: priced at standard"
                            % req["model"])
    if req["geo"] == "us":
        multiplier *= rates["inference_geo_us_multiplier"]
    tokens = sum(req[c] * Decimal(table[RATE_KEYS[c]]) for c in TOKEN_CLASSES) / MILLION
    searches = req["web_search"] * Decimal(rates["web_search_per_1000"]) / 1000
    return tokens * multiplier + searches, warnings


def empty_totals():
    return {"input_tokens": 0, "cache_write_5m_tokens": 0, "cache_write_1h_tokens": 0,
            "cache_read_tokens": 0, "output_tokens": 0, "web_search_requests": 0, "requests": 0,
            "cost_usd": Decimal(0), "cost_is_lower_bound": False}


def add(totals, req, cost):
    totals["input_tokens"] += req["input"]
    totals["cache_write_5m_tokens"] += req["cache_5m"]
    totals["cache_write_1h_tokens"] += req["cache_1h"]
    totals["cache_read_tokens"] += req["cache_read"]
    totals["output_tokens"] += req["output"]
    totals["web_search_requests"] += req["web_search"]
    totals["requests"] += 1
    if cost is None:
        totals["cost_is_lower_bound"] = True
    else:
        totals["cost_usd"] += cost


def build_report(root, rates, weeks, by, now):
    requests, malformed = read_requests(root)
    today = now.astimezone().date()
    current = today - timedelta(days=today.weekday())
    starts = [current - timedelta(weeks=i) for i in range(weeks)]
    rows = {s: {} for s in starts}
    week_totals = {s: empty_totals() for s in starts}
    grand = empty_totals()
    warnings = []
    for req in sorted(requests, key=lambda r: r["when"]):
        day = req["when"].astimezone().date()
        start = day - timedelta(days=day.weekday())
        if start not in rows:
            continue
        cost, warns = request_cost(req, rates)
        warnings.extend(w for w in warns if w not in warnings)
        name = req["model"] if by == "model" else req["project"]
        add(rows[start].setdefault(name, empty_totals()), req, cost)
        add(week_totals[start], req, cost)
        add(grand, req, cost)
    if malformed:
        warnings.append("skipped %d malformed transcript line(s)" % malformed)
    out_weeks = []
    for s in starts:
        year, week, _ = s.isocalendar()
        named = []
        for name in sorted(rows[s]):
            row = rows[s][name]
            if by == "model" and row["cost_is_lower_bound"]:
                row["cost_usd"] = None
            named.append(dict(name=name, **row))
        out_weeks.append({"week": "%d-W%02d" % (year, week), "start": s.isoformat(),
                          "end": (s + timedelta(days=6)).isoformat(), "partial": s == current,
                          "rows": named, "total": week_totals[s]})
    return {"rates_as_of": rates.get("as_of"), "rates_source": rates.get("source"), "by": by,
            "weeks": out_weeks, "total": grand, "requests_found": len(requests),
            "skipped_malformed_lines": malformed, "warnings": warnings}


def money(totals):
    cost = totals["cost_usd"]
    if cost is None or (totals["cost_is_lower_bound"] and cost == 0):
        return "unknown"
    return "$%s%s" % (format(cost.quantize(Decimal("0.01")), ","),
                      "+" if totals["cost_is_lower_bound"] else "")


def format_text(report):
    label = report["by"].capitalize()
    names = [r["name"] for w in report["weeks"] for r in w["rows"]] + [label, "Week total"]
    width = max(len(n) for n in names)
    head = "  %-*s %14s %14s %14s %12s %12s" % (width, label, "Input", "Cache write", "Cache read",
                                                "Output", "Cost")

    def line(name, t):
        return "  %-*s %14s %14s %14s %12s %12s" % (
            width, name, format(t["input_tokens"], ","),
            format(t["cache_write_5m_tokens"] + t["cache_write_1h_tokens"], ","),
            format(t["cache_read_tokens"], ","), format(t["output_tokens"], ","), money(t))

    out = ["Claude Code token usage, last %d week(s), by %s" % (len(report["weeks"]), report["by"]),
           ""]
    for w in report["weeks"]:
        start = datetime.strptime(w["start"], "%Y-%m-%d")
        end = datetime.strptime(w["end"], "%Y-%m-%d")
        title = "%s  %s - %s" % (w["week"], start.strftime("%a %d %b"), end.strftime("%a %d %b %Y"))
        out.append(title + ("  (this week, so far)" if w["partial"] else ""))
        if not w["rows"]:
            out += ["  no usage", ""]
            continue
        out.append(head)
        out += [line(r["name"], r) for r in w["rows"]]
        out += [line("Week total", w["total"]), ""]
    out.append("Total over %d week(s): %s  (%s requests)"
               % (len(report["weeks"]), money(report["total"]),
                  format(report["total"]["requests"], ",")))
    for warning in report["warnings"]:
        out.append("Warning: " + warning)
    if report["total"]["cost_is_lower_bound"]:
        out.append("A cost ending in + is a lower bound: it leaves out models without a rate.")
    out.append("")
    out.append("Estimate at Anthropic's public API list prices as of %s (%s). A Claude subscription "
               "(Pro, Max, Team) is billed a flat fee, so this is what the same usage would cost on "
               "the API, not your bill." % (report["rates_as_of"], report["rates_source"]))
    return "\n".join(out)


def as_json(report):
    def plain(value):
        if isinstance(value, Decimal):
            return float(value.quantize(Decimal("0.000001")))
        raise TypeError(type(value))

    return json.dumps(report, default=plain, indent=2)


def main(argv=None):
    config_dir = os.environ.get("CLAUDE_CONFIG_DIR") or os.path.expanduser("~/.claude")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--weeks", type=int, default=4, help="weeks to show, this one included")
    parser.add_argument("--root", default=os.path.join(config_dir, "projects"),
                        help="Claude Code's projects directory")
    parser.add_argument("--rates", default=str(Path(__file__).resolve().parents[1] / "rates.json"))
    parser.add_argument("--by", choices=("model", "project"), default="model")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    if args.weeks < 1:
        parser.error("--weeks must be at least 1")

    rates = load_rates(args.rates)
    report = build_report(args.root, rates, args.weeks, args.by, datetime.now().astimezone())
    if args.json:
        print(as_json(report))
    elif report["requests_found"] == 0:
        print("No Claude Code transcripts with token usage found under %s." % args.root)
    elif report["total"]["requests"] == 0:
        print("No Claude Code usage in the last %d week(s) (transcripts under %s)."
              % (args.weeks, args.root))
    else:
        print(format_text(report))
    return 0


if __name__ == "__main__":
    sys.exit(main())
