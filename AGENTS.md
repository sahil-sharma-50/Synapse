# Agent guide

Guidance for coding agents and contributors working in this repository. UI work also follows `synapse/src/AGENTS.md` and `DESIGN.md`.

## What this is

Synapse is a Windows-first desktop utility built with Tauri v2 (Rust backend) + React/TypeScript (frontend). A global hotkey (`Ctrl+Alt+Enter` by default) opens a radial menu at the cursor with Speech-to-Text, AI, Screenshot, Clipboard, Notepad (Notes Hub), Speak Selected Text, Settings, and Force Quit. macOS code exists but is untested.

Read `README.md` for current user-facing behavior and the top of `PROGRESS.md` for current status. Older `PROGRESS.md` entries and `synapse_prd.md` are historical; verify claims against the code before reusing them.

## Repo layout

- `synapse/` - the app (Tauri v2 + React/TS/Vite). See `synapse/README.md`.
- `spikes/` - throwaway proofs of concept, not part of the shipped app. See `spikes/asr-spike/README.md`.
- `CONTRIBUTING.md` - contributor setup, checks, and pull request guidance.
- `DESIGN.md` and `synapse/src/AGENTS.md` - UI guidance.
- `synapse_prd.md` - original v1 requirements and rationale (historical).
- `PROGRESS.md` - current snapshot followed by historical session notes.

## Commands

All run from `synapse/`:

```bash
npm ci
npm approve-scripts esbuild   # only if npm prompts on a fresh install
npm run tauri dev             # starts Vite + launches the Tauri app window
npm run tauri build           # production build, produces the NSIS .exe installer on Windows
npm run typecheck             # tsc --noEmit
npm run lint                  # eslint (react-hooks rules are the ones that matter here)
npm run test                  # vitest, the pure modules only
npm run format                # prettier --write over the repo
npm run guards                # repo-specific invariant checks (see below)
```

Rust, from `synapse/src-tauri/`:

```bash
cargo build
cargo test --lib              # unit tests (settings.rs, dictation_text.rs, model_download.rs, ...)
cargo test --lib <test_name>  # run a single test
cargo clippy --all-targets -- -D warnings   # CI runs this; the tree is clean, keep it that way
cargo fmt                     # rustfmt.toml sets max_width = 120 to match the existing style
```

## CI

`.github/workflows/pr.yml` runs on PRs and pushes to main: repo guards, frontend (typecheck/lint/test/build), Rust (clippy `-D warnings` + `cargo test --lib`, on `windows-latest`), and `cargo audit`. The changed-file formatting job runs on PRs. The NSIS installer build is a separate workflow, scoped to PRs touching packaging inputs plus manual dispatch, because it takes minutes.

**Prettier is a ratchet, rustfmt is a wall.** The frontend predates Prettier, so CI only checks the `.ts/.tsx/.css/.json/...` files a PR actually touches. Touching one means formatting it — `npm run format` on your own changes.

Rust is no longer scoped that way: the crate is fully rustfmt-clean and CI runs plain `cargo fmt --check`. Run `cargo fmt` before you push. The per-file version was **unfixable, not merely strict** — `rustfmt` follows `mod` declarations, so `rustfmt --check src/lib.rs` re-checks every module in the crate, and stable rustfmt has no `--skip-children` to opt out. That made "changed files only" a fiction: the first PR to touch `lib.rs` inherited the whole tree's formatting debt.

To retire the Prettier ratchet too, on a **clean working tree** (never mixed into feature work — a whitespace-only diff layered on real changes is what makes a PR unreviewable):

```bash
npm run format                                   # from synapse/
git commit -am "chore: apply prettier across the tree"
git rev-parse HEAD >> ../.git-blame-ignore-revs  # keep git blame pointing at authors
```

Then in `.github/workflows/pr.yml`, replace the `formatting` job's Prettier changed-files step with plain `npx prettier --check .`.

**The guards in `scripts/guards/` are the interesting part.** Each one protects an invariant with a _fail-silent_ mode — the kind where the code builds, runs, and quietly does the wrong thing, so neither the compiler nor a test would catch it:

- note colours match between `notes::COLORS` and `noteColors.ts` (backend rejects unknown colours)
- window labels agree across `lib.rs`, `App.tsx` and `capabilities/default.json`, including the `notes-hub` / `note-*` near-collision
- indeterminate meters nest their `-fill` child (a childless track renders as a frozen bar)
- no _new_ raw hex or bare-px spacing in window stylesheets, ratcheted against `css-baseline.json`
- `keyring` declares a native platform store per target (plain `keyring = "3"` compiles the mock and never persists)
- no credential-shaped field in `settings.rs`
- the pocket-tts version and ASR download size the UI states match what Rust pins
- the updater has a real signing pubkey, emits `.sig` artifacts, and points at this repo (each failure mode silently ships unverified or foreign installers)

They are grep-shaped, which means they can rot silently — rename a const and the pattern stops matching anything while still reporting "ok". So `scripts/guards/selftest.mjs` breaks each invariant in a copy of the tree and requires the matching guard to complain. CI runs the selftest _before_ the guards. Adding a guard means adding its selftest case.

Windows dev workflow when `npm run tauri dev`'s own output is unreliable to capture: run the Vite dev server and the built exe as two separate processes, redirecting the exe's stdout/stderr to a log file, then read the log after reproducing a bug. See `PROGRESS.md` "Dev workflow" for the exact PowerShell commands.

## Architecture

**Windows are routed by label, not URL hash.** Tauri escapes `#` in `WebviewUrl::App`, so hash-based routing silently fails (every window renders the wheel). `App.tsx` picks which component to render based on the window's label (overlay, notes-hub, clipboard, ai-panel, settings, onboarding). Sticky notes are created at runtime as `note-<id>`, matched by a `startsWith` check _before_ the switch — the label is the only channel that survives, so it carries the note id. `capabilities/default.json` uses a `note-*` glob for them. Careful: `notes-hub` does **not** match `note-` (it's `notes-`), but the two are one character apart.

**Utility windows hide, they don't close.** Notes Hub, Clipboard, AI Panel, and Settings intercept `CloseRequested` and call `hide()` instead of letting Tauri destroy the window — closing a Tauri window destroys it, making it unreusable. Two deliberate exceptions: Onboarding (destroyed on close since it only ever runs once) and individual sticky notes. The rule exists because `show()` on a destroyed window is a silent no-op, which only matters for windows summoned by a _fixed_ label; notes are rebuilt on demand by `open_note_window` (which must check `get_webview_window` first — Tauri panics on a duplicate label), and there are N of them, so hiding would leak a webview per note ever opened.

**Focus model: capture-then-restore, not non-activating windows.** A non-activating overlay (`WS_EX_NOACTIVATE`) was tried first and broke mouse clicks on Windows. The app now calls `GetForegroundWindow()` before showing any window and `SetForegroundWindow()` back before text injection or on dismiss. See PRD §6.1 for the full pivot rationale.

**Settings persistence.** `settings.rs` is a JSON store (not `tauri-plugin-store`); notes, clipboard history, AI history, and usage are stored in SQLite. Settings `load`/`save` take a `&Path` so they're unit-testable without a Tauri runtime. Unknown/missing fields default gracefully for forward/backward compat. A corrupt settings file falls back to defaults and is backed up to `.bak`. `update_settings` writes the file then broadcasts a `settings-changed` event, since long-lived windows like the AI panel are only ever hidden and won't otherwise notice a change.

**API keys never touch `settings.json`.** They go through the OS keychain via the `keyring` crate (`set_api_key`/`delete_api_key`/`has_api_key`). `keyring` must be declared with the `windows-native`/`apple-native` feature per-target in `Cargo.toml` — plain `keyring = "3"` silently compiles an in-memory mock store that always reports success but never actually persists anything.

**AI chat** streams over raw HTTP + blocking SSE (no official Anthropic/OpenAI Rust SDK exists) via `ai-delta`/`ai-done`/`ai-error` Tauri events. `ai.rs` is a pure HTTP/SSE module with no file I/O, model defaults, or TTS knowledge baked in; `lib.rs`'s `send_ai_message` resolves the model from settings and owns the speech policy through an `on_delta` callback. Conversation history is a `Vec<(role, text)>` in Tauri managed state (`Conversation`), capped at 20 turns and re-sent in full each request.

**Hybrid mode is one tool-calling agent.** `hybrid::run` keeps only model-free fast paths (stop words, numbered-choice follow-ups, "open Chrome", and `browser::is_model_free_command` one-step browser commands like "scroll down" / "pause it"); everything else, chat included, goes to `agent::run`. `agent.rs` is a pure loop over `Model` and `Toolbox` traits (tested with scripted fakes) plus the real `AppToolbox`. Tools (`agent_tools.rs`) cover the Chrome companion, apps and file search (through `desktop_commands::run_native`, so the orb's numbered choices still work), file writing (`agent_files.rs`: Desktop/Documents/Downloads only, junction-safe, 200 KB text), Windows Settings (`agent_settings.rs`: an `ms-settings:` allowlist and `set_text_size`) and on-screen UI Automation. The model is `settings.ai.agent_model` (default `openai/gpt-6.1-terra`) via OpenRouter, else OpenAI, metered like every other call. Confirmation is enforced in Rust (`agent_tools::review_screen`, `agent_files::write_review`, the companion's `prepare` review), never left to the model; screen tools refuse Chrome windows so web pages are only driven through the companion. Workflows still use `browser::run_workflow` and `hybrid::desktop_task`.

**Sentence-streamed speech.** `sentences.rs` splits the AI stream into speakable chunks as deltas arrive, so audio starts after the first sentence instead of after the whole reply. It is pure and table-tested. `tts_pocket.rs` queues clips onto **one** long-lived `rodio::Sink` — the audio thread creates its `OutputStream` once and never drops it, because rebuilding per clip (the original design) makes gapless playback impossible. Drain is detected by polling `sink.empty()` **gated on an `EndOfUtterance` marker**, never `sleep_until_end()`: that method is one-shot per sink (rodio takes the receiver and never restores it) and blocking on it would make barge-in impossible. `generation` is per-_utterance_; the sidecar's line-pairing id is a separate `request_seq`.

**Speech-to-text** uses `parakeet-rs` with the Parakeet TDT 0.6B v2 ONNX model (int8, ~630 MB), not checked into the repo. `model_download.rs` is a pure, Tauri-free resumable downloader: `.part` files during download, `Range` requests to resume, rejects truncated downloads, skips if already present. Mic capture via `cpal` resamples the device's native config to 16kHz mono — requesting 16kHz mono directly from the device fails on real hardware. Silence detection is RMS energy thresholding, not ONNX VAD (a planned VAD crate didn't compile against `parakeet-rs`'s `ort` version). **Dictation does not auto-stop by default** — it runs until the user presses Enter or clicks the listening circle. The RMS silence stop is still there but gated behind `settings.voice.auto_stop_on_silence` (default false); the RMS value itself is computed unconditionally because it drives the live level meter (`dictation-tick`). `MAX_RECORD_MS` is 5 minutes and is a runaway guard, not a UX mechanism.

**A transcript is post-processed before it is pasted, and no step may lose it.** `spawn_recording` runs `dictation_text::clean` (pure, offline: fillers, spoken line breaks, the user's dictionary) and then, only if `settings.dictation.polish` is not `"off"`, `polish_dictation`. Polish returns `Option`: no key, exhausted budget, a provider error, a 20 s timeout, or a reply `polish::accept` rejects all yield `None`, and the cleaned transcript is pasted instead. It calls `ai::complete`, not `stream_chat` — `stream_chat` broadcasts `ai-delta`, which would print the polish into an open AI panel. `dictation_history` keeps text (`dictations`, capped at 200, clearable, skipped when `save_history` is off) apart from counts (`dictation_days`), so totals never depend on stored content. Hold-to-talk (`dictation.hold_to_talk`, default off) stops a recording on the shortcut's `Released` event only after a 450 ms hold, so a tap keeps its old meaning.

**Text injection** is clipboard paste-and-restore via `enigo` + `tauri-plugin-clipboard-manager`.

**Clipboard history watches by polling `GetClipboardSequenceNumber`**, not `AddClipboardFormatListener` — a listener needs an HWND with a message pump, i.e. subclassing a Tauri window's wndproc, which already failed here once (WRY silently re-subclasses the overlay). Critically, `inject.rs` exposes a `ClipboardGuard` that suppresses the watcher around Synapse's own clipboard writes: `paste_text` writes _twice_ (the injected text, then the restored previous contents), so without it every dictation and paste would be logged back as things the user copied. The guard is a **counter, not a bool** (paste/copy nest in the speak-selected path) plus a 600 ms tail (the OS reports the bump asynchronously, after the function returns) plus a last-write content check.

**Rust source map** (`synapse/src-tauri/src/`): `lib.rs` (orchestration and windows), `asr.rs` (speech-to-text), `dictation_text.rs` + `polish.rs` + `dictation_history.rs` (transcript clean-up, AI polish, history and totals), `inject.rs` (text injection and clipboard guard), `notes.rs`, `clipboard_history.rs`, `ai_history.rs`, `ai_usage.rs`, `storage.rs` (SQLite), `ai.rs`, `desktop.rs` and `hybrid.rs` (assisted desktop actions), `agent.rs` + `agent_tools.rs` + `agent_files.rs` + `agent_settings.rs` (the unified assistant), `screenshot.rs`, `sentences.rs`, `settings.rs`, `model_download.rs`, `tts.rs`, `tts_setup.rs`, `tts_pocket.rs`, `updater.rs`.

**In-app updates are `tauri-plugin-updater`, and the signature check is the whole point.** An updater downloads an executable and runs it, so it is the highest-consequence path in the app. The plugin fetches the signed `latest.json` from the endpoint in `tauri.conf.json`, verifies the installer's minisign signature against the pinned `pubkey` **before** executing anything, and installs. This was hand-rolled first — GitHub API, asset picking, manual download — and the version that reviewed badly was not the code but the trust model: byte-count validation is not integrity, and no amount of host pinning substitutes for a signature. Don't reintroduce a bespoke path here.

Three ways to silently break it, all guarded (`scripts/guards/update-feed.mjs`):

- **A placeholder or empty `pubkey`** ships a build whose only integrity check cannot pass. It fails open in the sense that matters — you find out long after release.
- **`bundle.createUpdaterArtifacts: false`** produces releases with no `.sig` files, so the updater 404s on a manifest that was never generated. `.github/workflows/build.yml` deliberately turns this **off** for PR builds via `tauri.pr-build.conf.json`, because `tauri build` hard-fails without `TAURI_SIGNING_PRIVATE_KEY` and that secret must never be reachable from a fork PR. `release.yml` is the only path that signs.
- **An endpoint pointing at the wrong repository** installs someone else's binary. This shipped once already.

`updater.rs` is now just the part the plugin cannot know: `installer/hooks.nsh` drops a `.fresh-install` marker on _every_ install, upgrades included, and `run()` reads that as "show onboarding". So `download_update` leaves a `.update-pending` marker first, and `run()` consumes both to tell an upgrade from a first install — without it every update dumps a long-time user back into first-run setup.

**Microsoft Store (MSIX) is a second channel for the same exe.** The Store listing is "Synapse Voice" (Partner Center product `9PDDK7S60F73`). `npm run store:msix` builds the exe with `tauri build --no-bundle` and packs `src-tauri/store/AppxManifest.xml` + `Assets/` into an unsigned `target/msix/SynapseVoice_<version>_x64.msix`. Partner Center signs MSIX itself, so no certificate is involved. The manifest's `Identity` Name/Publisher must match Partner Center → Product identity exactly. A Store install must not self-update: `updater::channel()` detects package identity (`GetCurrentPackageFullName`) at runtime, `check_for_update`/`download_update` refuse on the Store channel, and Settings → Updates shows a Store link instead. MSIX virtualises _new_ AppData folders into `%LOCALAPPDATA%\Packages\<PFN>\LocalCache`, but writes in place to folders that already exist. So on a machine with an NSIS install the packaged copy shares `%APPDATA%\com.synapse.app`. Test with `npm run store:msix -- -Register` (Developer Mode). Listing copy and the `runFullTrust` justification are in `src-tauri/store/LISTING.md`.

Releases go out by pushing a `v*` tag, which runs `release.yml`. The version in `package.json`, `Cargo.toml` and `tauri.conf.json` must agree, and the release must not stay a draft — the endpoint resolves through `releases/latest/download/latest.json`.

**Frontend source map** (`synapse/src/`): `App.tsx` (router by window label), `Wheel.tsx` + `wedges.ts` (radial menu), `NotesHub.tsx` + `RichNoteEditor.tsx` + `StickyNote.tsx`, `Clipboard.tsx`, `AiPanel.tsx` (voice orb), `Settings.tsx` + `settings/` (Controls, Dictation, Wheel & color, AI, Voice, Clipboard, Usage, Conversations, Updates), `Onboarding.tsx`, `theme.css` (design tokens), `modelDownload.ts`, `ttsSetup.ts`, `models.ts` (shared settings and model catalog).

**One design system, in `theme.css`.** Colour, spacing, type, radius, elevation and motion are all tokens there; window stylesheets must not type raw hex values or bare pixel gaps. Before it existed the same background was retyped in four files and error red existed in three shades. Two rules from it are easy to break: declare elevation **once** (a border or a shadow, never both), and keep note colours in `noteColors.ts` in step with `notes::COLORS` in Rust — the backend rejects any colour it doesn't know.

**Indeterminate progress meters need a fill child.** Both meter styles animate via a _descendant_ selector (`.ob-meter-idle .ob-meter-fill`, `.set-meter-idle .set-meter-fill`). Rendering the track as a childless `<div className="ob-meter ob-meter-idle" />` produces a permanently frozen empty bar that users read as a hang — always nest the `-fill` div, even when there's no percentage to show.

## Platform notes

- Dev machine is Windows-only. Every macOS-specific code path (`tauri-nspanel`, vibrancy, Gatekeeper/TCC behavior, `#[cfg(target_os = "macos")]`) is written but completely untested. Treat any macOS claim as unverified until run on real hardware.
- Windows Smart App Control can block Cargo build-script binaries (`os error 4551`). If builds start failing that way, check Settings → Privacy & security → Windows Security → App & browser control.
