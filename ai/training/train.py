#!/usr/bin/env python3
"""Fine-tune Qwen3-0.6B into the Aether Core candidate with LoRA.

This is a small, inspectable training loop over Transformers + PEFT. It does not
use a hosted trainer and makes no network call: the base model must already be
present locally. The base weights are never modified; only adapter files are
written. Resume is supported from a PEFT checkpoint.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import platform
import random
import sys
import time
from pathlib import Path
from typing import Any

import torch
from peft import LoraConfig, PeftModel, get_peft_model
from transformers import AutoModelForCausalLM, AutoTokenizer

from prompt import SYSTEM_PROMPT

HERE = Path(__file__).resolve().parent
DEFAULT_CONFIG = HERE / "configs" / "aether_core_lora.json"


def load_config(path: Path) -> dict[str, Any]:
    config = json.loads(path.read_text(encoding="utf-8"))
    required = {
        "base_model",
        "base_revision",
        "local_model",
        "train_file",
        "validation_file",
        "output_dir",
        "seed",
        "max_sequence_length",
        "epochs",
        "learning_rate",
        "batch_size",
        "gradient_accumulation",
        "warmup_steps",
        "lora",
        "target_modules",
    }
    missing = required - set(config)
    if missing:
        raise SystemExit(f"config missing: {sorted(missing)}")
    return config


def resolve(path: str) -> Path:
    candidate = Path(path)
    return candidate if candidate.is_absolute() else (HERE / candidate).resolve()


def read_rows(path: Path) -> list[dict[str, Any]]:
    rows = []
    with path.open(encoding="utf-8") as fh:
        for line in fh:
            if line.strip():
                rows.append(json.loads(line))
    if not rows:
        raise SystemExit(f"no rows in {path}")
    return rows


def set_seed(seed: int) -> None:
    random.seed(seed)
    os.environ["PYTHONHASHSEED"] = str(seed)
    torch.manual_seed(seed)
    if torch.cuda.is_available():
        torch.cuda.manual_seed_all(seed)


def render(tokenizer, messages: list[dict[str, str]], generation: bool) -> str:
    try:
        return tokenizer.apply_chat_template(
            messages,
            tokenize=False,
            add_generation_prompt=generation,
            enable_thinking=False,
        )
    except TypeError:
        return tokenizer.apply_chat_template(
            messages,
            tokenize=False,
            add_generation_prompt=generation,
        )


def encode_example(tokenizer, row: dict[str, Any], max_length: int) -> dict[str, torch.Tensor]:
    user, assistant = row["messages"][0]["content"], row["messages"][1]["content"]
    prompt_messages = [
        {"role": "system", "content": SYSTEM_PROMPT},
        {"role": "user", "content": user},
    ]
    prefix = render(tokenizer, prompt_messages, generation=True)
    full = render(
        tokenizer,
        prompt_messages + [{"role": "assistant", "content": assistant}],
        generation=False,
    )
    prefix_ids = tokenizer(prefix, add_special_tokens=False)["input_ids"]
    full_ids = tokenizer(full, add_special_tokens=False)["input_ids"]
    if full_ids[: len(prefix_ids)] != prefix_ids:
        raise SystemExit(f"{row['id']}: chat template is not prefix-stable")
    if len(full_ids) > max_length:
        full_ids = full_ids[:max_length]
    if len(prefix_ids) >= len(full_ids):
        raise SystemExit(f"{row['id']}: no assistant tokens after truncation")
    labels = [-100] * len(prefix_ids) + full_ids[len(prefix_ids) :]
    return {
        "input_ids": torch.tensor(full_ids, dtype=torch.long),
        "labels": torch.tensor(labels, dtype=torch.long),
        "attention_mask": torch.ones(len(full_ids), dtype=torch.long),
    }


def collate(batch: list[dict[str, torch.Tensor]], pad_id: int) -> dict[str, torch.Tensor]:
    width = max(item["input_ids"].numel() for item in batch)
    input_ids = torch.full((len(batch), width), pad_id, dtype=torch.long)
    labels = torch.full((len(batch), width), -100, dtype=torch.long)
    mask = torch.zeros((len(batch), width), dtype=torch.long)
    for i, item in enumerate(batch):
        n = item["input_ids"].numel()
        input_ids[i, :n] = item["input_ids"]
        labels[i, :n] = item["labels"]
        mask[i, :n] = item["attention_mask"]
    return {"input_ids": input_ids, "labels": labels, "attention_mask": mask}


def batches(rows: list[dict[str, Any]], size: int, seed: int, epoch: int):
    order = list(range(len(rows)))
    random.Random(seed + epoch).shuffle(order)
    for start in range(0, len(order), size):
        yield [rows[i] for i in order[start : start + size]]


def evaluate(model, tokenizer, rows: list[dict[str, Any]], config: dict[str, Any]) -> float:
    model.eval()
    total, count = 0.0, 0
    with torch.no_grad():
        for row in rows:
            item = encode_example(tokenizer, row, config["max_sequence_length"])
            batch = collate([item], tokenizer.pad_token_id)
            loss = model(**batch).loss
            total += float(loss)
            count += 1
    model.train()
    return total / max(count, 1)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--config", type=Path, default=DEFAULT_CONFIG)
    parser.add_argument("--max-steps", type=int, default=0, help="stop after N optimizer steps (smoke test)")
    parser.add_argument("--epochs", type=int, default=0, help="override configured epochs")
    parser.add_argument("--output", type=Path, default=None, help="override adapter output directory")
    parser.add_argument("--resume", type=Path, default=None)
    args = parser.parse_args()

    config = load_config(args.config)
    if args.epochs:
        config["epochs"] = args.epochs
    output = (args.output or resolve(config["output_dir"])).resolve()
    output.mkdir(parents=True, exist_ok=True)
    base = resolve(config["local_model"])
    if not (base / "model.safetensors").exists() or (base / "model.safetensors").stat().st_size < 100_000_000:
        raise SystemExit(f"base weights are missing or incomplete: {base / 'model.safetensors'}")

    set_seed(int(config["seed"]))
    threads = min(12, os.cpu_count() or 1)
    torch.set_num_threads(threads)
    started = time.time()

    tokenizer = AutoTokenizer.from_pretrained(base, local_files_only=True, trust_remote_code=False)
    if tokenizer.pad_token_id is None:
        tokenizer.pad_token = tokenizer.eos_token
    model = AutoModelForCausalLM.from_pretrained(
        base,
        local_files_only=True,
        trust_remote_code=False,
        dtype=torch.float32,
    )
    model.config.use_cache = False

    if args.resume:
        model = PeftModel.from_pretrained(model, args.resume, is_trainable=True)
    else:
        lora = config["lora"]
        model = get_peft_model(
            model,
            LoraConfig(
                r=int(lora["r"]),
                lora_alpha=int(lora["alpha"]),
                lora_dropout=float(lora["dropout"]),
                bias="none",
                task_type="CAUSAL_LM",
                target_modules=list(config["target_modules"]),
            ),
        )
    model.train()
    trainable = sum(p.numel() for p in model.parameters() if p.requires_grad)
    total_params = sum(p.numel() for p in model.parameters())

    train_rows = read_rows(resolve(config["train_file"]))
    val_rows = read_rows(resolve(config["validation_file"]))
    encoded = [encode_example(tokenizer, row, config["max_sequence_length"]) for row in train_rows]
    lengths = sorted(item["input_ids"].numel() for item in encoded)
    print(
        f"base={base.name} train={len(train_rows)} val={len(val_rows)} "
        f"tokens(median={lengths[len(lengths)//2]}, max={lengths[-1]}) "
        f"trainable={trainable:,}/{total_params:,} threads={threads}",
        flush=True,
    )

    optimizer = torch.optim.AdamW(
        [p for p in model.parameters() if p.requires_grad],
        lr=float(config["learning_rate"]),
        weight_decay=0.0,
    )
    updates_per_epoch = math.ceil(len(train_rows) / (int(config["batch_size"]) * int(config["gradient_accumulation"])))
    total_updates = updates_per_epoch * int(config["epochs"])
    scheduler = torch.optim.lr_scheduler.LambdaLR(
        optimizer,
        lambda step: min(1.0, (step + 1) / max(1, int(config["warmup_steps"])))
        * max(0.0, 1.0 - step / max(1, total_updates)),
    )

    history: list[dict[str, Any]] = []
    step, micro, running = 0, 0, 0.0
    stopped_early = False
    for epoch in range(int(config["epochs"])):
        for batch_rows in batches(train_rows, int(config["batch_size"]), int(config["seed"]), epoch):
            items = [encode_example(tokenizer, row, config["max_sequence_length"]) for row in batch_rows]
            loss = model(**collate(items, tokenizer.pad_token_id)).loss
            (loss / int(config["gradient_accumulation"])).backward()
            running += float(loss)
            micro += 1
            if micro % int(config["gradient_accumulation"]) != 0:
                continue
            torch.nn.utils.clip_grad_norm_([p for p in model.parameters() if p.requires_grad], 1.0)
            optimizer.step()
            scheduler.step()
            optimizer.zero_grad(set_to_none=True)
            step += 1
            entry = {
                "step": step,
                "epoch": epoch + 1,
                "loss": round(running / micro, 5),
                "lr": round(scheduler.get_last_lr()[0], 8),
                "elapsed_s": round(time.time() - started, 1),
            }
            history.append(entry)
            print(json.dumps(entry), flush=True)
            running, micro = 0.0, 0
            if args.max_steps and step >= args.max_steps:
                stopped_early = True
                break
        checkpoint = output / f"checkpoint-epoch-{epoch + 1}"
        model.save_pretrained(checkpoint)
        tokenizer.save_pretrained(checkpoint)
        print(f"saved {checkpoint}", flush=True)
        if stopped_early:
            break

    model.save_pretrained(output)
    tokenizer.save_pretrained(output)
    val_loss = evaluate(model, tokenizer, val_rows, config)
    report = {
        "schema": 1,
        "candidate": "aether-core-0.6b",
        "base_model": config["base_model"],
        "base_revision": config["base_revision"],
        "base_path": str(base.relative_to(HERE.parent.parent)) if base.is_relative_to(HERE.parent.parent) else str(base),
        "adapter_path": str(output),
        "seed": config["seed"],
        "epochs_requested": int(config["epochs"]),
        "optimizer_steps": step,
        "stopped_early": stopped_early,
        "train_examples": len(train_rows),
        "validation_examples": len(val_rows),
        "trainable_parameters": trainable,
        "total_parameters": total_params,
        "validation_loss": round(val_loss, 5),
        "duration_s": round(time.time() - started, 1),
        "config": config,
        "history": history,
        "environment": {
            "python": platform.python_version(),
            "platform": platform.platform(),
            "torch": torch.__version__,
            "cuda": torch.cuda.is_available(),
            "threads": threads,
        },
    }
    (output / "training_report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    (output / "TRAINING_LOG.md").write_text(
        "# Aether Core LoRA training\n\n"
        f"- Base: `{config['base_model']}` at `{config['base_revision']}`\n"
        f"- Examples: {len(train_rows)} train, {len(val_rows)} validation\n"
        f"- Optimizer steps: {step}; validation loss: {val_loss:.5f}\n"
        f"- Trainable parameters: {trainable:,} / {total_params:,}\n"
        f"- Duration: {report['duration_s']} s on {platform.platform()} (CUDA: {torch.cuda.is_available()})\n"
        f"- Adapter: `{output}`\n\n"
        "Loss is next-token cross-entropy on assistant tokens only; prompt tokens are masked.\n",
        encoding="utf-8",
    )
    print(f"done: {step} steps, val_loss={val_loss:.5f}, {report['duration_s']}s", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
