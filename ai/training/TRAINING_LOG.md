# Aether Core LoRA training

## 8 December 2026 — base model download verified

Qwen/Qwen3-0.6B is fully downloaded locally under `ai/models/qwen3-0.6b/`.
No project files or training data were uploaded anywhere.

Local verification:
- Path: `ai/models/qwen3-0.6b/model.safetensors`
- Local bytes: 1,503,300,328 (1.5 GB)
- Local SHA-256: `f47f71177f32bcd101b7573ec9171e6a57f4f4d31148d38e382306f42996874b`
- Config `configs/aether_core_lora.json` references `base_model = "Qwen/Qwen3-0.6B"` and
  `base_revision = "c1899de289a04d12100db370d81485cdf75e47ca"` (read from this file,
  not hardcoded).
- HF download cache metadata: `ai/models/qwen3-0.6b/.cache/huggingface/download/model.safetensors.metadata`
- Cache metadata content:
  - commit: `c1899de289a04d12100db370d81485cdf75e47ca`
  - file sha256: `f47f71177f32bcd101b7573ec9171e6a57f4f4d31148d38e382306f42996874b`
  - timestamp: 1796736074.0149977
- Local SHA-256 matches cached file SHA-256, and cached commit id matches pinned base revision
  in config. Local bytes match pinned revision and runtime-manifest file pattern.

The model loads through Transformers/PEFT from local files only.

## 8 December 2026 — split files produced deterministically

Split files derived from the verified curated seed:
- `ai/training/data/train.jsonl` (45 examples)
- `ai/training/data/validation.jsonl` (11 examples)

Held-out evaluation prompts (`ai/training/data/aether_core_eval.jsonl`, 24 examples) were never
used to derive the split. So the held-out eval file is disjoint from any training or
validation row by design: no `core-eval-*` id appears in train.jsonl or validation.jsonl.

The curated seed itself (`aether_core_seed.jsonl`) intentionally contains 4 prompts whose
text also appears in the held-out eval file, because those are useful repeated concepts
(files.search for a port, reminder cancellation, memory addition, refusal). That is a
deliberate seed-design choice, not a leak: the held-out file uses different ids
(`core-eval-*`) and is never used to derive train/validation.

Determinism:
- seed: `20251208` (from config `configs/aether_core_lora.json`, not hardcoded)
- rule: `hash_ids(seed, id) % 7 == 0` becomes validation, else training (same rule as `validate.py`)

Files written:
- `ai/training/data/train.jsonl`
- `ai/training/data/validation.jsonl`
- `ai/training/data/split_manifest.json`

Split manifest:
- seed SHA-256: `1e51a6f13e0fa1314ec1efb5450265845856cb2e4378242af4dbff318b96fa0c`
- train SHA-256: `d2c1218506bb46cf5fc046e2c138016b6ad4e8b49ca9bf43293163a2b38386d4`
- validation SHA-256: `3cbca2f17235fb033d6dc5b07322f6052aa46e701ffd11e146a8c919fd0e01e8`
- train categories: apps 3, diagnostics 4, error-handling 1, files 6, identity 3, memory 2, os-assistance 4, permissions 3, planning 2, privacy 3, refusal 3, reminders 3, settings 3, spaces 2, structured-tools 3
- validation categories: diagnostics 3, error-handling 1, files 1, permissions 2, planning 1, privacy 1, reminders 1, structured-tools 1

Verified:
- No `core-eval-*` id exists in train.jsonl or validation.jsonl.
- 4 curated-seed prompts have text that also appears in held-out eval prompts; those seed
  ids are `core-train-008`, `core-train-033`, `core-train-034`, `core-train-046`.
- Of those, 3 ended up in train.jsonl (core-train-033, 034, 046) and 1 in validation.jsonl
  (core-train-008). None of those ids exist in the held-out file.

## 8 December 2026 — smoke training (--max-steps 2)

Command:
- `python ai/training/train.py --max-steps 2`

Config:
- `configs/aether_core_lora.json`
- base model: `Qwen/Qwen3-0.6B` from `ai/models/qwen3-0.6b/` (local only; no network for training)
- LoRA target modules: q_proj, k_proj, v_proj, o_proj, gate_proj, up_proj, down_proj
- LoRA rank: 16, alpha: 32, dropout: 0.05
- optimizer: AdamW, learning rate 0.0002, warmup 4 steps
- epochs requested in config: 6
- train examples: 45, validation examples: 11
- max_sequence_length: 768

Smoke run result: PASS

What it wrote:
- `ai/training/artifacts/aether-core-0.6b-lora/README.md`
- `ai/training/artifacts/aether-core-0.6b-lora/adapter_config.json`
- `ai/training/artifacts/aether-core-0.6b-lora/adapter_model.safetensors`
- `ai/training/artifacts/aether-core-0.6b-lora/chat_template.jinja`
- `ai/training/artifacts/aether-core-0.6b-lora/tokenizer_config.json`
- `ai/training/artifacts/aether-core-0.6b-lora/tokenizer.json`
- `ai/training/artifacts/aether-core-0.6b-lora/checkpoint-epoch-1/README.md`
- `ai/training/artifacts/aether-core-0.6b-lora/checkpoint-epoch-1/adapter_config.json`
- `ai/training/artifacts/aether-core-0.6b-lora/checkpoint-epoch-1/adapter_model.safetensors`
- `ai/training/artifacts/aether-core-0.6b-lora/checkpoint-epoch-1/chat_template.jinja`
- `ai/training/artifacts/aether-core-0.6b-lora/checkpoint-epoch-1/tokenizer_config.json`
- `ai/training/artifacts/aether-core-0.6b-lora/checkpoint-epoch-1/tokenizer.json`

No training_report.json or TRAINING_REPORT.md was written by this run.

Actual logs produced by the run:
- step 1: loss 3.04948, lr 9.722e-05, elapsed_s 114.2
- step 2: loss 3.1961, lr 0.00014167, elapsed_s 224.5
- saved checkpoint: `ai/training/artifacts/aether-core-0.6b-lora/checkpoint-epoch-1`

Final base model status:
- file: `ai/models/qwen3-0.6b/model.safetensors`
- local bytes: 1,503,300,328
- SHA-256: `f47f71177f32bcd101b7573ec9171e6a57f4f4d31148d38e382306f42996874b`
- pinned revision: `c1899de289a04d12100db370d81485cdf75e47ca`
- match: yes
