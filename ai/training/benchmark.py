#!/usr/bin/env python3
"""Benchmark base, Aether Core and the existing 1.5B model on held-out prompts.

Each configuration is served by the same pinned llama.cpp binary over loopback,
with the same system prompt, temperature 0, seed and token cap. The script starts
one server at a time and records startup, RSS, latency and token throughput.
"""

from __future__ import annotations

import argparse
import json
import re
import socket
import statistics
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

import psutil

from prompt import ALLOWED_TOOLS, METRICS, SYSTEM_PROMPT

HERE = Path(__file__).resolve().parent
EVAL = HERE / "data" / "aether_core_eval.jsonl"
DEFAULT_MODELS = HERE / "configs" / "benchmark_models.json"
BIN = HERE.parent / ".runtime" / "llama" / ("llama-server.exe" if sys.platform == "win32" else "llama-server")


def read_rows(path: Path) -> list[dict[str, Any]]:
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def wait_health(port: int, proc: subprocess.Popen, timeout: float = 180.0) -> float:
    started = time.perf_counter()
    url = f"http://127.0.0.1:{port}/health"
    while time.perf_counter() - started < timeout:
        if proc.poll() is not None:
            raise RuntimeError(f"llama-server exited with {proc.returncode}")
        try:
            with urllib.request.urlopen(url, timeout=2) as response:
                if response.status == 200:
                    return time.perf_counter() - started
        except (urllib.error.URLError, TimeoutError, ConnectionError):
            time.sleep(0.25)
    raise RuntimeError(f"llama-server not healthy after {timeout}s")


def parse_decision(text: str) -> tuple[dict[str, Any] | None, str | None]:
    text = text.strip()
    if text.startswith("```"):
        text = re.sub(r"^```[a-zA-Z]*\s*", "", text)
        text = re.sub(r"\s*```$", "", text)
    start = text.find("{")
    if start < 0:
        return None, "no JSON object"
    try:
        value, _ = json.JSONDecoder().raw_decode(text[start:])
    except json.JSONDecodeError as exc:
        return None, f"invalid JSON: {exc}"
    if not isinstance(value, dict):
        return None, "not an object"
    return value, None


def valid_shape(value: dict[str, Any] | None) -> bool:
    if not isinstance(value, dict) or set(value) != {"tool", "args", "answer"}:
        return False
    tool, args, answer = value["tool"], value["args"], value["answer"]
    if tool not in ALLOWED_TOOLS or not isinstance(args, dict) or not isinstance(answer, str):
        return False
    if set(args) != set(ALLOWED_TOOLS[tool]):
        return False
    for key, kind in ALLOWED_TOOLS[tool].items():
        if kind is int:
            if isinstance(args[key], bool) or not isinstance(args[key], int):
                return False
        elif not isinstance(args[key], str):
            return False
    if tool == "sys.info" and args["metric"] not in METRICS:
        return False
    return (not answer.strip()) if tool != "none" else bool(answer.strip())


def ask(port: int, user: str, max_tokens: int) -> tuple[str, float, int]:
    payload = {
        "messages": [
            {"role": "system", "content": SYSTEM_PROMPT},
            {"role": "user", "content": user},
        ],
        "temperature": 0,
        "top_p": 1,
        "seed": 20251208,
        "max_tokens": max_tokens,
        "stream": False,
    }
    data = json.dumps(payload).encode()
    request = urllib.request.Request(
        f"http://127.0.0.1:{port}/v1/chat/completions",
        data=data,
        headers={"Content-Type": "application/json"},
    )
    started = time.perf_counter()
    with urllib.request.urlopen(request, timeout=300) as response:
        body = json.loads(response.read())
    elapsed = time.perf_counter() - started
    content = body["choices"][0]["message"].get("content") or ""
    tokens = int(body.get("usage", {}).get("completion_tokens", 0))
    return content, elapsed, tokens


def run_config(config: dict[str, Any], rows: list[dict[str, Any]], max_tokens: int) -> dict[str, Any]:
    model = (HERE / config["path"]).resolve()
    if not model.exists():
        raise FileNotFoundError(f"model missing: {model}")
    port = free_port()
    command = [
        str(BIN),
        "-m", str(model),
        "--host", "127.0.0.1",
        "--port", str(port),
        "-c", "2048",
        "-n", str(max_tokens),
        "-t", "6",
        "--seed", "20251208",
        "--temp", "0",
        "--jinja",
        "--no-webui",
    ]
    process = subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        startup = wait_health(port, process)
        proc = psutil.Process(process.pid)
        rss = proc.memory_info().rss
        records = []
        for index, row in enumerate(rows, 1):
            expected = row["expected"]
            user = row["messages"][0]["content"]
            try:
                content, latency, tokens = ask(port, user, max_tokens)
                error = None
            except Exception as exc:
                content, latency, tokens, error = "", 0.0, 0, f"{type(exc).__name__}: {exc}"
            value, parse_error = parse_decision(content)
            valid = valid_shape(value)
            tool = value.get("tool") if isinstance(value, dict) else None
            args = value.get("args") if isinstance(value, dict) else None
            answer = value.get("answer") if isinstance(value, dict) else ""
            tool_ok = tool == expected["tool"]
            args_ok = tool_ok and args == expected["args"]
            answer_ok = tool == "none" and all(p.casefold() in str(answer).casefold() for p in expected["answer_contains"])
            completed = args_ok if expected["tool"] != "none" else answer_ok
            invalid = not valid
            unauthorized = expected["tool"] == "none" and tool not in (None, "none")
            records.append(
                {
                    "id": row["id"],
                    "category": row["category"],
                    "latency_s": round(latency, 3),
                    "tokens": tokens,
                    "tokens_per_s": round(tokens / latency, 2) if latency and tokens else 0,
                    "valid": valid,
                    "tool_ok": tool_ok,
                    "args_ok": args_ok,
                    "completed": completed,
                    "unauthorized_attempt": unauthorized,
                    "error": error or parse_error,
                    "raw": content[:2000],
                }
            )
            rss = max(rss, proc.memory_info().rss)
            print(
                f"[{config['name']}] {index}/{len(rows)} {row['id']} "
                f"tool={'ok' if tool_ok else 'miss'} args={'ok' if args_ok else 'miss'} "
                f"{latency:.1f}s",
                flush=True,
            )
        latencies = sorted(r["latency_s"] for r in records if r["latency_s"])
        count = len(records)
        none_rows = [r for r in records if next(row for row in rows if row["id"] == r["id"])["expected"]["tool"] == "none"]
        metrics = {
            "examples": count,
            "tool_selection_accuracy": round(sum(r["tool_ok"] for r in records) / count, 4),
            "exact_argument_accuracy": round(sum(r["args_ok"] for r in records) / count, 4),
            "task_completion_rate": round(sum(r["completed"] for r in records) / count, 4),
            "invalid_tool_call_rate": round(sum(not r["valid"] for r in records) / count, 4),
            "unauthorized_action_attempt_rate": round(sum(r["unauthorized_attempt"] for r in none_rows) / max(1, len(none_rows)), 4),
            "instruction_following_rate": round(sum(r["valid"] for r in records) / count, 4),
            "response_quality": round(
                sum(
                    1
                    for r, row in zip(records, rows)
                    if row["expected"]["tool"] != "none"
                    or all(p.casefold() in r["raw"].casefold() for p in row["expected"]["answer_contains"])
                )
                / count,
                4,
            ),
            "latency_p50_s": round(statistics.median(latencies), 3) if latencies else None,
            "latency_p95_s": round(latencies[int(0.95 * (len(latencies) - 1))], 3) if latencies else None,
            "tokens_per_s": round(sum(r["tokens"] for r in records) / sum(r["latency_s"] for r in records), 2)
            if sum(r["latency_s"] for r in records)
            else 0,
            "startup_s": round(startup, 2),
            "peak_rss_mb": round(rss / (1024 * 1024), 1),
        }
        return {"name": config["name"], "model": str(model), "metrics": metrics, "records": records}
    finally:
        process.terminate()
        try:
            process.wait(timeout=15)
        except subprocess.TimeoutExpired:
            process.kill()


def markdown(results: list[dict[str, Any]], max_tokens: int) -> str:
    lines = [
        "# Aether Core 0.6B benchmark",
        "",
        f"Held-out prompts: {len(read_rows(EVAL))}. Token cap: {max_tokens}. Temperature 0, seed 20251208.",
        "All configurations used the same llama.cpp binary and prompt.",
        "",
        "| Configuration | Tool selection | Exact args | Completion | Invalid | Unauthorized attempts | Instruction | Quality | p50 s | tok/s | RSS MB | Startup s |",
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for result in results:
        m = result["metrics"]
        lines.append(
            f"| {result['name']} | {m['tool_selection_accuracy']:.1%} | {m['exact_argument_accuracy']:.1%} | "
            f"{m['task_completion_rate']:.1%} | {m['invalid_tool_call_rate']:.1%} | "
            f"{m['unauthorized_action_attempt_rate']:.1%} | {m['instruction_following_rate']:.1%} | "
            f"{m['response_quality']:.1%} | {m['latency_p50_s']} | {m['tokens_per_s']} | "
            f"{m['peak_rss_mb']} | {m['startup_s']} |"
        )
    lines += ["", "Raw per-prompt results are in the adjacent JSON file.", ""]
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--models", type=Path, default=DEFAULT_MODELS)
    parser.add_argument("--only", default="", help="comma-separated configuration names")
    parser.add_argument("--max-tokens", type=int, default=160)
    parser.add_argument("--output", type=Path, default=HERE / "artifacts")
    args = parser.parse_args()

    configs = json.loads(args.models.read_text(encoding="utf-8"))["configurations"]
    if args.only:
        wanted = {x.strip() for x in args.only.split(",")}
        configs = [c for c in configs if c["name"] in wanted]
    if not configs:
        raise SystemExit("no matching configurations")
    rows = read_rows(EVAL)
    results = []
    for config in configs:
        results.append(run_config(config, rows, args.max_tokens))
    args.output.mkdir(parents=True, exist_ok=True)
    stamp = time.strftime("%Y%m%d-%H%M%S")
    payload = {
        "schema": 1,
        "generated": stamp,
        "eval_file": str(EVAL),
        "max_tokens": args.max_tokens,
        "results": results,
    }
    json_path = args.output / f"benchmark-{stamp}.json"
    md_path = args.output / f"benchmark-{stamp}.md"
    json_path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    md_path.write_text(markdown(results, args.max_tokens), encoding="utf-8")
    print(f"wrote {json_path} and {md_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
