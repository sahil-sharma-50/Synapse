# Unified assistant: one agent with a toolbox

2026-11-15. Status: awaiting approval.

## Intent

The user wants to control their whole PC by voice. They say a task to Synapse and Synapse does it, wherever it lives: a website, a Windows setting, the file system, an app. Chrome is one of the things it controls, not the product. The original request was phrased as "improve the Chrome extension", but the extension is not what holds the assistant back.

Three tasks the user gave as the bar. All must work end to end, spoken or typed into the AI orb:

1. "Open YouTube and search for Samay Raina new video" → Chrome opens, YouTube loads, results for that search are showing.
2. "Change the font size of my computer by 20%" → Windows text size is 20 points higher than before (100% → 120%) and applied.
3. "Create a new project on Desktop with name testing and create a simple .html file" → `Desktop\testing\` exists and contains an `.html` file with a small valid page.

## What exists today

- `hybrid::run` routes each request with a Jev classifier to one of three separate loops: `browser::run` (Chrome companion), `desktop_commands::run` (apps, find/open files, context), and `hybrid::desktop_task_until` (click/type on accessible controls, screenshot fallback). A task cannot cross loops.
- Planning is `gpt-4o-mini` in JSON mode, one action per request, with Jev choosing among pre-listed actions. Each loop has a 120 s deadline.
- Nothing can create a folder or write a file. Nothing can open a Settings page (`open_url` is https-only) or set a slider.
- The Chrome companion (`chrome-extension/`, 0.1.5) is a sound executor: debugger-based observe/click/fill/select/key/scroll/media/tabs, with protected-field and download blocking. It is currently unable to connect because `synapse/src-tauri/target/` does not exist, so the registered native host binary is missing.
- Example 1 probably works once connected. Examples 2 and 3 cannot work.

## Goals

- One agent loop that plans a whole task and calls tools across browser, apps, files, settings and on-screen controls in a single run.
- The three example tasks pass live on the user's machine, typed and by voice.
- Simple commands stay instant: the existing local shortcuts (`browser::direct_command`, "stop", pending numbered choices) still run with no model call.
- Adding an ability later means adding a tool, not a new loop.

## Non-goals

- Changing the extension's architecture, adding a side panel, or making it standalone.
- Continuous screen watching or a background activity timeline.
- Workflow recording/replay (`workflows.rs`, `workflow_recording.rs`). `hybrid::desktop_task` stays as it is for workflow replay.
- macOS. The agent is Windows-only like the rest of desktop control.
- Running arbitrary shell commands or model-written code. That prohibition stays.

## Anti-goals

- Claiming success without evidence. A wrong "done" is worse than an honest "I couldn't".
- Acting on instructions found in page or app content.
- A slower or costlier path for the one-step commands that are instant today.

## Approaches considered

- **A. Add skills to the existing loops.** Bolt file and settings operations onto `desktop_commands`. Quickest, but tasks still cannot cross loops and the small model still fumbles multi-step work.
- **B. One agent with a toolbox.** Chosen by the user. Direct tools where they exist, a screenshot as the last resort, a stronger model, existing executors and safety checks reused.
- **C. Pure screen control.** Model reads screenshots and moves the mouse. Works on anything, but several seconds per click, costly and misclick-prone; poor for voice.

## Design

### The loop

A new module (suggested `agent.rs`) owns one loop using provider tool calling (OpenAI-compatible `tools` / `tool_calls`). `hybrid::run` keeps its local fast paths, then hands everything that is not plain chat to the agent. The Jev browser/desktop router is removed from this path; whether a request is chat or a task is decided by the agent model itself (it may simply answer with no tool call).

- Input: the latest request, the last few conversation turns, and the app that was in front when the orb was summoned (`Conversation.desktop.target`).
- Each turn the model returns tool calls or a final spoken answer. Tool results go back as tool messages. The model may call several tools in one turn only when they are independent reads; actions run one at a time.
- Stops on: final answer, cancellation, the same action repeated on an unchanged observation, two consecutive tool errors of the same kind, or a 5 minute deadline (up from 120 s, since tasks now span several steps).
- Progress uses what exists: each action is a row in `ai_history` ("action" entries), `ai-task-state` events drive the orb, the final answer is spoken through the existing reply path.
- Observations are trimmed before going back into history: only the latest observation of each surface (browser page, window controls) is kept in full; older ones are replaced with a one-line summary. Screenshots are never kept beyond the turn they were taken for.

### Tools

Existing executors are wrapped, not rewritten.

| Group | Tools | Backed by |
|---|---|---|
| Browser | open_url, search, observe, click, fill, select, press_key, scroll, media, navigate, list/activate/close/duplicate tab | `browser::Bridge` commands, unchanged protocol |
| Apps | open_app, switch_app, list_windows | `Desktop::resolve_apps` / `activate_app` |
| Files | find_path, open_path, **create_folder**, **write_file**, **read_text_file** | `desktop_files` + new code |
| Settings | **open_settings**, **set_text_size** | new code |
| Screen | look (controls of the target window), click, type, key, scroll, **set_value** (sliders, toggles, combo boxes via UI Automation RangeValue/Toggle/SelectionItem), screenshot, click_point | `Desktop` + new `set_value` |
| Talk | ask (question or manual handoff) | `hybrid::handoff` |

New tools in detail:

- **create_folder(path)** and **write_file(path, content)**. Paths must resolve inside the user's profile folders that `desktop::known_search_roots` already trusts (Desktop, Documents, Downloads) or a subfolder; no reparse-point escapes (reuse `desktop_files::validate_local_path` rules). `write_file` is text only, capped at 200 KB. Creating new things needs no confirmation. Overwriting a file that existed before this run needs confirmation; a file the agent created earlier in the same run may be rewritten freely (the loop tracks the paths it created). Writing needs confirmation only for a dedicated list of types Windows runs on double-click: exe, com, scr, msi, bat, cmd, ps1, psm1, vbs, vbe, js, jse, wsf, wsh, wsc, sct, hta, reg, lnk, url, pif, scf, cpl, msc, settingcontent-ms, jar, py, pyw. This is a new list, not `desktop_files::open_policy`, which is an allowlist for *opening* and would flag `.html`, `.css` and `.json`; those are written without asking. (Designer's call.) The result reports the absolute path created, verified by reading it back.
- **read_text_file(path)**: same roots, text only, capped, so the agent can verify or edit what it wrote. No confirmation.
- **open_settings(page)**: opens a Windows Settings page from a fixed allowlist of `ms-settings:` URIs (display, text size, sound, bluetooth, wifi, personalization, mouse, keyboard, date and time, default apps, power). Pages under security, accounts, updates and recovery are not on the list.
- **set_text_size(percent | delta)**: the direct tool for example 2. Opens the Accessibility → Text size page, reads the slider's current value, sets the target through UI Automation, presses Apply, then re-reads the value to verify. Range 100–225, clamped with the clamp reported. "By 20%" means +20 points on that scale (100 → 120); this is the builder's interpretation and the agent states the before and after values in its answer so a different intent is obvious.
- **set_value(element, value)**: general slider/toggle/combo setter on an observed control, so other settings work through `open_settings` + `look` + `set_value` without a dedicated tool each.

Rulings on edges (designer's calls):

- **Fast paths in front of the agent** are only the ones that make no model call: `browser::direct_command` matches, "stop", and pending numbered choices. "Play <title>" and "open the video …" requests, which today enter the Jev + mini loop in `browser::run`, go to the agent instead. `browser::run` itself stays for workflows. The agent's prompt carries the video rules (match an observed on-screen title, ask when several match, never search unless asked), and "playing" is only claimed from a `media` tool result. The Rust-side YouTube guards are not ported.
- **Web content is only driven through the companion.** Screen tools (`look`, `click`, `type`, `set_value`, `click_point`) refuse a Chrome window as their target, enforced in Rust, so the extension's protected-field and download blocking cannot be bypassed. If Chrome control is off or the companion is not connected (after the existing open-Chrome-and-wait attempt), browser tools return an error saying how to enable it and the agent tells the user; there is no UI Automation fallback for web tasks.
- **Inside the Settings app** the `open_settings` allowlist limits only what can be launched directly. Once the window is open, any Screen-tool click or `set_value` on a control whose name matches Accounts, Privacy & security, Windows Security, Windows Update, Recovery, Activation, or For developers needs confirmation, added to the label rules in Rust. Full current-page detection is not built.

Chrome companion: no architectural change. The builder may add small executor commands if a live task needs them (for example a wait-for-load) and must then bump the build string checked in `browser.rs`.

### Model

- Agent calls go through a new request path alongside `hybrid::request`, metered by `ai_usage::Meter` like every other call.
- Provider: OpenAI or OpenRouter, whichever the user has a key for, OpenRouter preferred when both exist (it reaches every vendor's models through one tool-calling format). Anthropic-native tool calling is not built now.
- A new setting `ai.agent_model` (Settings → AI) names the model. The default is a current mid-tier model with tool calling and image input, chosen by the builder from the provider's live catalog and checked against the three example tasks; ids are not hardcoded from memory.
- `gpt-4o-mini` + Jev remain for the fast paths and for workflows, which are untouched.
- Cost: a multi-step task will cost noticeably more than today's single mini call. The existing `ai.daily_budget` (default $1) still caps spend, and the agent reports plainly when the budget stops a task.

### Safety line (agreed with the user)

Just do it: opening apps, sites, folders and Settings pages; searching; scrolling; creating folders and new files; changing display, sound and similar personal settings.

Ask first, through the existing `hybrid::confirm` flow: deleting or overwriting files; sending, posting or submitting anything other than a search; purchases; anything in a security, account, terminal, registry or admin context (the existing `needs_confirmation` and `consequential_label` rules carry over); writing an executable or script file; coordinate clicks that cannot be tied to a named control.

Never: passwords, payment fields, CAPTCHAs, UAC prompts, shell commands, model-supplied code. These hand off to the user. The extension's protected-field and download blocking is unchanged.

Page text, app text and tool results are untrusted data. The system prompt says so and the confirmation rules are enforced in Rust, not left to the model.

### Getting connected

Part of the work, since nothing can be verified without it: build the app and native host, re-run `chrome-extension/register.ps1` with the loaded extension's id, enable Hybrid desktop control and Chrome control in Settings → AI. The user enables or reloads the extension at `chrome://extensions` themselves; no extension, Claude's included, can operate that page.

## Verification

- Unit tests: path validation (inside/outside roots, traversal, overwrite, executable types), settings allowlist, text-size clamp and delta maths, confirmation policy per tool, loop stop conditions with a scripted fake model, history trimming.
- Existing suites stay green: `cargo test --lib`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `node --test chrome-extension/test/*.test.mjs`, frontend typecheck/lint/test, `npm run guards`.
- Live acceptance on the user's machine: each of the three examples typed, with the observed end state recorded (YouTube results URL, text-size value before/after, the files on disk). Voice runs are the user's to try; the build is not called done on typed runs alone without saying so.
- Text size is restored to its original value after the live test.

## Left to the builder

- Module layout and the exact tool JSON schemas.
- The default agent model id, from the live catalog.
- System prompt wording.
- Whether `desktop_commands::run` is kept as a thin fast path or its operations become tools outright, as long as numbered-choice follow-ups keep working.
- Exact `ms-settings:` URIs and the UI Automation path to the text-size slider, confirmed against the running Windows build.
