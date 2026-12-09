# Aether AI models and runtimes

Checked 5 December 2026. Licences and versions are from the projects' own
repositories and release pages, not from memory.

## Runtime evaluation

| Runtime | Licence | Format | Acceleration | Tool calling | Verdict |
|---|---|---|---|---|---|
| **llama.cpp** (chosen) | MIT | GGUF | CPU, Metal, CUDA, Vulkan | native for Qwen 2.5, Llama 3.x, Hermes, Functionary via `--jinja` | single binary, no Node/Python in the hot path, widest GGUF coverage |
| ONNX Runtime GenAI v0.17.0 | MIT | ONNX | CPU, CUDA, DirectML, OpenVINO, QNN, WebGPU | grammar-constrained (JSON schema) | strongest on Windows NPUs; needs an export pipeline per model |
| LiteRT-LM v0.18.1 | Apache-2.0 | .litertlm | GPU, NPU | limited | Android-first; not a desktop fit |
| ExecuTorch v1.5.1 | BSD | .pte | CPU/GPU/NPU delegates | via tooling | best for PyTorch shops; per-device build |
| MLC LLM | Apache-2.0 | compiled | Metal, Vulkan, CUDA, WebGPU | limited | browser/edge focus |

**Why llama.cpp.** The inference runs next to the control plane on a Linux
desktop with no GPU guarantee. GGUF is a single file, the runtime is one binary,
and the licence is MIT. Native tool calling for Qwen 2.5 matters because V2 plans
need structured tool calls; ONNX GenAI's grammar approach is equally good but adds
a conversion step we cannot test here.

**What we lose.** ONNX Runtime GenAI's DirectML/QNN path is better on Copilot+
class hardware. If AetherOS targets those devices, the `Inference` protocol in
`inference.py` is the seam to add it without touching policy or tools.

## Model profiles

Hardware-based, offered at install with the RAM cost shown before download. All
are Apache-2.0 (Qwen 2.5 family) and support native tool calling.

| Profile | Model | On disk (Q4_K_M) | Resident | Minimum RAM | Notes |
|---|---|---|---|---|---|
| Minimal | Qwen2.5-1.5B-Instruct | ~1.0 GB | ~1.2 GB | 8 GB | default; answers short factual questions well, weak at multi-step reasoning |
| Balanced | Qwen2.5-3B-Instruct | ~2.1 GB | ~2.3 GB | 16 GB | better grounding; cannot coexist with the 550 MB idle target on a 4 GB guest |
| Quality | Qwen2.5-7B-Instruct | ~4.4 GB | ~4.8 GB | 32 GB | opt-in only, never shipped |

The 4 GB benchmark guest can run the Minimal profile with the model loaded, and
only because the model unloads after 300 s idle. Shipping 3B by default would
make the AetherOS memory gate a fiction.

## Verified local run (5 December 2026, Windows)

Real inference, not a plan. Pinned artefacts:

| Item | Value |
|---|---|
| Runtime | llama.cpp `b13004`, asset `llama-b13004-bin-win-cpu-x64.zip`, MIT |
| Runtime version string | `version: 1.1.1-dev (build 13004, commit a105b1924)`, built with Clang 22.1.8 for Windows x86_64 |
| Runtime source | `https://github.com/ggml-org/llama.cpp/releases/tag/b13004` |
| Model | Qwen2.5-1.5B-Instruct, Q4_K_M, Apache-2.0 |
| Model file | `qwen2.5-1.5b-instruct-q4_k_m.gguf` |
| Model bytes | 1,117,320,736 |
| Model source | `https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF` |
| sha256 | `6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e` |
| Host | Windows 11 10.0.26300, AMD Ryzen AI 7 445 (6C/12T, Zen 5), 23.7 GiB RAM |

Acquisition is one command, `python ai/scripts/fetch-runtime.py`. It records the
hashes in `ai/.runtime/manifest.json` and refuses to rename a file whose size does
not match, so nothing truncated ever reaches the loader.

The GitHub `latest` release points at a nightly marker (`v1.1.1`) with a single
`nightly-tag.txt` asset; the downloadable builds live under `bNNNNN` tags. This
release publishes no AVX2 zip, only `cpu-x64`, which loads a per-architecture
backend DLL at runtime (`ggml-cpu-zen4.dll` is one of the shipped backends).

Verification runs before load every time:

```
$ python ai/scripts/real-roundtrip.py
model: qwen2.5-1.5b-instruct-q4_k_m.gguf
sha256: 6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e
expected: 6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e
bytes:  1117320736 (expected 1117320736)
verify: PASS
```

A defect found on the way: the first download ended at 377,654,202 bytes and
hashed to `ffbffb8a…`. Hugging Face truncated the body and the original script
renamed whatever arrived. The fetcher now resumes across dropped connections
until the byte count matches, and refuses the file otherwise.

## Integrity

- Every model is declared in `models.toml` with a `sha256` and a `ram_mb`.
- `ModelManager.verify` and `local_server.verify_model` hash the file and refuse
  to load on mismatch, on a missing file, or on a manifest entry without a hash.
- Models are staged at build time and never downloaded by the running system.
  There is no auto-update path for weights.

Tests: `test_index_model_audit.TestModelManager` (6 cases, including a deliberate
hash mismatch) and `test_real_runtime.TestRealRuntime` (hash checked before the
server starts).

## Consent and lifecycle

- Installing a model is a user action that shows disk and RAM cost first.
- The model loads on first request and unloads after 300 s idle
  (`ModelManager.maybe_unload`), which is what keeps idle memory near zero.
- `aether model status` reports the loaded model and its idle time.
- No model is ever downloaded silently, and no API key exists to configure.

## Tool calling

Tool selection is constrained rather than requested. `grammar.py` holds a GBNF
grammar with four productions (`files.search`, `files.read`, `sys.info`, `none`),
each carrying the full argument set the registry requires, so the model cannot
emit an unknown tool or a missing key. Prompting uses ChatML with five worked
examples; the same questions with a plain `system:` prefix made the model ramble
and quote JSON back at the user.

Measured on the host above: the model chose `sys.info` for a memory question,
`files.search` for a document question, and `files.read` with the exact path for
a read request, which the Broker then refused as protected data.

## Honest gaps

- All numbers here are Windows x86-64 CPU-only. No Linux measurement exists, and
  working set is not RSS.
- The 3B and 7B profiles were not run; their resident figures remain the
  manifest's declared `ram_mb`, labelled as such.
- Quantisation trade-offs are the usual quality/size trade; the defaults favour
  RAM because the target machine has 4 GB.
- `ggml-cpu-zen4.dll` ships with the build, but which backend the runtime selects
  was not recorded, so no claim is made about the instruction set in use.
