# screen-answerer

Fast, platform-aware question answerer written in Rust. Reads questions visible on a page, sends them to **any OpenAI-compatible** chat endpoint in one batched request, and produces answer cards — inline next to each question, or in a global edge dock.

Clean-room rewrite of `vbatecan/netacad-autoanswer`. No original JavaScript reused.

## Why this exists

The original extension was NetAcad-only, browser-bound, and Gemini-specific. This version:

- Runs as a native Rust CLI/core (fast async, low overhead).
- Talks to `/v1/chat/completions` — Ollama, LM Studio, vLLM, 9router, OpenAI, OpenRouter, anything compatible.
- Supports four platform profiles with their own selectors and default placement.
- Answers multiple questions in **one** request, with concurrent batch support.

## Platforms

| Platform | Hosts | Default placement | Selectors |
|---|---|---|---|
| `netacad` | `*.netacad.com` | inline | `mcq-view`, `object-matching-view` inside `app-root → page-view → article-view → block-view` |
| `wayground` | `*.wayground.com`, `*.quizizz.com` | inline | `.question-text`, `[data-testid*=question]`, roles radio/checkbox |
| `googleform` | `docs.google.com/forms/*` | inline | `[role=group]`, `.Qr7ZDa`, form inputs |
| `custom` | any page | **edge dock** | generic headings/question-like text + nearby labels/options |

Auto-detection uses hostname; `--platform` overrides it.

## Speed

- `tokio` async runtime, `reqwest` with rustls, connection pooling.
- One batched request per page: N questions → 1 API call.
- `answer_batches_concurrently` runs up to `ai.concurrency` batches in parallel via `buffer_unordered`.
- Release profile: thin LTO, single codegen unit, symbol stripping, abort-on-panic.

## Install / build

```bash
cargo build --release
cargo test
```

Binary: `target/release/screen-answerer`

## Configure

`screen-answerer config --init` creates `config.toml` in your config dir. Example:

```toml
platform = "custom"
edge_side = "right"
edge_width = 360
auto_process = true
max_questions = 60

[ai]
base_url = "http://127.0.0.1:20128/v1"
api_key = "sk-..."
model = "local-model"
temperature = 0.1
max_tokens = 1024
timeout_secs = 30
concurrency = 8
```

`base_url` must be the OpenAI-compatible root (ending in `/v1`). No API key needed for local servers — leave `api_key` empty.

## Use

```bash
# From a page snapshot JSON file
screen-answerer answer --file examples/snapshot.json --platform googleform --placement edge --dock

# From stdin
type examples\snapshot.json | screen-answerer answer --platform custom

# Interactive
screen-answerer repl
```

Snapshot format:

```json
{
  "url": "https://...",
  "title": "Quiz",
  "text": "Which layer routes?\\nWhat is 2+2?",
  "nodes": [
    { "selector": "[role=group]", "text": "Which layer routes?", "visible": true },
    { "selector": "[role=radio]", "text": "Network", "visible": true }
  ]
}
```

Output is a JSON `RenderPlan` with one card per question: index, question, answer, anchor selector, elapsed ms, and placement. With `--dock` in edge mode, a self-contained `answers.html` is written to the config dir under `overlay/`.

## Architecture

| Module | Role |
|---|---|
| `model.rs` | Platform, placement, question, answer, config, chat types |
| `platform.rs` | Host detection, per-platform selectors and placement defaults |
| `scrape.rs` | `DomScraper` trait + implementation over `PageSnapshot` |
| `ai.rs` | OpenAI-compatible chat client, batching, concurrent batches, response parsing |
| `render.rs` | Builds `RenderPlan` / answer cards |
| `overlay.rs` | Writes edge-dock HTML and inline directives |
| `config.rs` | TOML config load/save |
| `main.rs` | CLI (`config`, `answer`, `repl`) |

## Notes

- The endpoint must return `choices[0].message.content`. JSON `{"answers":[...]}` preferred; plain arrays and newline lists also parsed.
- Matching questions get `A: option /// B: option` strings. Open-ended questions get short direct answers.
- The HTML dock escapes all text before embedding.
- Built with the Konoha workflow: `check_readiness` → `@anbu` execution → `cargo test` → `@kage` review gate.

## Browser extension (Rust/WASM core)

The same Rust core is compiled to WebAssembly and shipped as a Chrome MV3 extension under `extension/`.

```bash
wasm-pack build wasm --target web --out-dir ../extension/wasm --release
```

- `extension/manifest.json` — `<all_urls>` content script, background, popup.
- `extension/content.js` — thin shim: builds a `PageSnapshot`, calls the WASM `extract`/`ask`/`plan` functions, renders cards inline or in the edge dock.
- `wasm/src/lib.rs` — `wasm-bindgen` exports; extraction and rendering reuse the Rust core; the AI call uses browser `fetch`, so no Rust HTTP stack in WASM.
- Load unpacked: `chrome://extensions/` → Developer mode → select `extension/`.
- Set the OpenAI-compatible base URL / model in the popup (same settings as the CLI).

The extension and CLI share `model.rs`, `platform.rs`, `scrape.rs`, and `render.rs` — one implementation, two hosts.

## License

MIT

### Extension privacy
Open the extension popup on a tab to send the extracted questions. The extension does not automatically read tabs or inject a floating button. The shortcut works only with a loopback provider already granted through the popup; a remote provider always requires the popup. Chrome requests optional access to the selected provider host; the request uses the exact configured URL and never follows redirects. Remote providers require HTTPS. Answers are displayed in the selected page, where the page can read them.

The service worker stores credentials in trusted local extension storage, not in Chrome Sync, and does not expose them to page scripts. On upgrade it removes the old synced credentials after migrating any saved key; changing the provider URL does not reuse a key. Rotate keys previously synced if you do not trust all devices on your Chrome profile.
