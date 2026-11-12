import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { PROVIDER_LABELS, type Provider, type Settings } from "../models";
import {
  POLISH_STYLES,
  formatDuration,
  shareText,
  type DictationEntry,
  type DictationStats,
} from "../dictationStats";
import { ShortcutKeys } from "./ShortcutRecorder";
import { MicIcon, SparkleIcon, TrashIcon, WaveIcon } from "./icons";

interface DictationSectionProps {
  settings: Settings;
  onChange: (settings: Settings) => void;
}

interface Overview {
  stats: DictationStats;
  entries: DictationEntry[];
}

const MAX_ENTRIES = 200;

function when(timestamp: number): string {
  return new Date(timestamp).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
  });
}

export default function DictationSection({ settings, onChange }: DictationSectionProps) {
  const dictation = settings.dictation;
  const [overview, setOverview] = useState<Overview | null>(null);
  const [loadError, setLoadError] = useState("");
  const [hasKey, setHasKey] = useState<boolean | null>(null);
  const [notice, setNotice] = useState("");
  const [confirming, setConfirming] = useState(false);
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");

  const refresh = useCallback(() => {
    invoke<Overview>("get_dictation_overview")
      .then((next) => {
        setOverview(next);
        setLoadError("");
      })
      .catch((cause) => setLoadError(String(cause)));
  }, []);

  useEffect(() => {
    refresh();
    const unlisten = listen("dictation-recorded", refresh);
    return () => {
      unlisten.then((stop) => stop());
    };
  }, [refresh]);

  useEffect(() => {
    invoke<Record<Provider, boolean>>("provider_status")
      .then((status) => setHasKey(status[settings.ai.provider]))
      .catch(() => setHasKey(null));
  }, [settings.ai.provider]);

  function update(patch: Partial<Settings["dictation"]>) {
    onChange({ ...settings, dictation: { ...dictation, ...patch } });
  }

  function copy(text: string, done: string) {
    navigator.clipboard
      .writeText(text)
      .then(() => setNotice(done))
      .catch(() => setNotice("Couldn't reach the clipboard. Try again."));
  }

  function addEntry(event: React.FormEvent) {
    event.preventDefault();
    const spoken = from.trim();
    if (!spoken || !to.trim()) return;
    const others = dictation.replacements.filter(
      (entry) => entry.from.toLowerCase() !== spoken.toLowerCase(),
    );
    update({ replacements: [...others, { from: spoken, to: to.trim() }] });
    setFrom("");
    setTo("");
  }

  const stats = overview?.stats;
  const entries = overview?.entries ?? [];
  const peak = Math.max(1, ...(stats?.recent.map((day) => day.words) ?? []));
  const polishing = dictation.polish !== "off";
  const dictionaryFull = dictation.replacements.length >= MAX_ENTRIES;

  return (
    <div className="set-section">
      <div className="set-page-head">
        <h2 className="set-title">Dictation</h2>
        <p className="set-subtitle">
          Press <ShortcutKeys value={settings.shortcuts.dictation} /> in any app and talk. Speech is
          recognised on this PC; what you say next is up to the options below.
        </p>
      </div>

      {loadError && (
        <p className="set-error" role="alert">
          Couldn't load your dictation totals. {loadError}
        </p>
      )}
      <div className="set-dict-totals" aria-busy={!overview && !loadError}>
        <div className="set-card">
          <span className="set-sublabel">Words dictated</span>
          <strong>{stats ? stats.words.toLocaleString() : "–"}</strong>
          <span className="set-sublabel">{stats ? `${stats.words_today} today` : " "}</span>
        </div>
        <div className="set-card">
          <span className="set-sublabel">Typing time saved</span>
          <strong>{stats ? formatDuration(stats.minutes_saved) : "–"}</strong>
          <span className="set-sublabel">Estimate, against 40 words a minute</span>
        </div>
        <div className="set-card">
          <span className="set-sublabel">Speaking pace</span>
          <strong>{stats?.speaking_wpm ? `${stats.speaking_wpm} wpm` : "–"}</strong>
          <span className="set-sublabel">
            {stats ? `${stats.sessions.toLocaleString()} dictations` : " "}
          </span>
        </div>
        <div className="set-card">
          <span className="set-sublabel">Day streak</span>
          <strong>{stats ? stats.streak_days : "–"}</strong>
          <span className="set-sublabel">
            {stats?.streak_days ? "Dictate tomorrow to keep it" : "Starts with your next dictation"}
          </span>
        </div>
      </div>

      {stats && stats.words > 0 && (
        <div className="set-card set-usage-chart">
          <svg viewBox="0 0 640 120" role="img" aria-labelledby="dictation-chart-title">
            <title id="dictation-chart-title">
              Words dictated per day over the last {stats.recent.length} days
            </title>
            <line x1="0" y1="96" x2="640" y2="96" />
            {stats.recent.map((day, index) => {
              const width = 640 / stats.recent.length;
              const height = (day.words / peak) * 84;
              return (
                <g key={day.day}>
                  <rect
                    x={index * width + 3}
                    y={96 - Math.max(1, height)}
                    width={width - 6}
                    height={Math.max(1, height)}
                  >
                    <title>
                      {day.day}: {day.words.toLocaleString()} words
                    </title>
                  </rect>
                  {(index === 0 || index === stats.recent.length - 1) && (
                    <text
                      x={index === 0 ? 3 : 637}
                      y="114"
                      textAnchor={index === 0 ? "start" : "end"}
                    >
                      {index === 0 ? day.day.slice(5) : "Today"}
                    </text>
                  )}
                </g>
              );
            })}
          </svg>
          <div className="set-row set-actions">
            <button
              className="set-btn set-btn-quiet"
              onClick={() => copy(shareText(stats), "Summary copied. Paste it anywhere.")}
            >
              Copy a summary to share
            </button>
          </div>
        </div>
      )}
      <p className="set-hint" role="status">
        {notice}
      </p>

      <h3 className="set-card-title">Clean-up</h3>
      <div className="set-card">
        <label className="set-card-row">
          <span className="set-row-icon">
            <WaveIcon />
          </span>
          <span className="set-label-stack">
            <span className="set-label">Remove “um” and “uh”</span>
            <span className="set-sublabel">Hesitation sounds only. Your words stay as spoken.</span>
          </span>
          <input
            type="checkbox"
            className="set-switch"
            checked={dictation.remove_fillers}
            onChange={(event) => update({ remove_fillers: event.target.checked })}
          />
        </label>
        <label className="set-card-row">
          <span className="set-label-stack">
            <span className="set-label">Spoken line breaks</span>
            <span className="set-sublabel">
              Say “new line” or “new paragraph” on its own, between sentences
            </span>
          </span>
          <input
            type="checkbox"
            className="set-switch"
            checked={dictation.spoken_commands}
            onChange={(event) => update({ spoken_commands: event.target.checked })}
          />
        </label>
        <label className="set-card-row">
          <span className="set-row-icon">
            <MicIcon />
          </span>
          <span className="set-label-stack">
            <span className="set-label">Hold to talk</span>
            <span className="set-sublabel">
              Hold the shortcut while you speak and release to finish. A quick tap still records
              until you press Enter.
            </span>
          </span>
          <input
            type="checkbox"
            className="set-switch"
            checked={dictation.hold_to_talk}
            onChange={(event) => update({ hold_to_talk: event.target.checked })}
          />
        </label>
      </div>
      <p className="set-hint">Clean-up runs on this PC and adds no delay.</p>

      <h3 className="set-card-title">AI polish</h3>
      <div className="set-card">
        <label className="set-card-row">
          <span className="set-row-icon">
            <SparkleIcon />
          </span>
          <span className="set-label-stack">
            <span className="set-label">Rewrite what I say</span>
            <span className="set-sublabel">
              {POLISH_STYLES.find((style) => style.id === dictation.polish)?.detail}
            </span>
          </span>
          <select
            className="set-input set-input-compact"
            value={dictation.polish}
            onChange={(event) => update({ polish: event.target.value as typeof dictation.polish })}
          >
            {POLISH_STYLES.map((style) => (
              <option key={style.id} value={style.id}>
                {style.label}
              </option>
            ))}
          </select>
        </label>
        {polishing && hasKey === false && (
          <div className="set-card-row set-error" role="alert">
            <span>
              Polish needs a {PROVIDER_LABELS[settings.ai.provider]} API key. Until one is saved,
              dictation pastes the unpolished text.
            </span>
            <div className="set-control">
              <button
                className="set-btn set-btn-quiet"
                onClick={() => invoke("open_settings", { section: "ai" })}
              >
                Add a key
              </button>
            </div>
          </div>
        )}
      </div>
      <p className="set-hint">
        {polishing
          ? `Each dictation is sent as text to ${PROVIDER_LABELS[settings.ai.provider]} using your key and counts toward your daily AI limit. Audio never leaves this PC. If the request fails or takes over 20 seconds, the unpolished text is pasted instead.`
          : "Off keeps dictation fully offline. Turning it on sends the transcribed text, never audio, to your AI provider."}
      </p>

      <h3 className="set-card-title">Dictionary and snippets</h3>
      <div className="set-card">
        {dictation.replacements.map((entry) => (
          <div className="set-card-row set-dict-entry" key={entry.from}>
            <span className="set-label">{entry.from}</span>
            <span className="set-sublabel set-dict-text">{entry.to}</span>
            <div className="set-control">
              <button
                className="set-btn set-btn-quiet"
                aria-label={`Remove ${entry.from}`}
                onClick={() =>
                  update({
                    replacements: dictation.replacements.filter((item) => item !== entry),
                  })
                }
              >
                Remove
              </button>
            </div>
          </div>
        ))}
        <form className="set-card-row set-dict-form" onSubmit={addEntry}>
          <input
            className="set-input"
            aria-label="When I say"
            placeholder="When I say…"
            maxLength={80}
            value={from}
            onChange={(event) => setFrom(event.target.value)}
          />
          <textarea
            className="set-input"
            aria-label="Type this"
            placeholder="Type this…"
            rows={1}
            maxLength={2000}
            value={to}
            onChange={(event) => setTo(event.target.value)}
          />
          <button className="set-btn" disabled={!from.trim() || !to.trim() || dictionaryFull}>
            Add
          </button>
        </form>
      </div>
      <p className="set-hint">
        {dictionaryFull
          ? `The dictionary holds ${MAX_ENTRIES} entries. Remove one to add another.`
          : "Fix names the recogniser gets wrong (“sinapse” to “Synapse”), or expand a short phrase into longer text (“my address”). Matches whole words in any capitalisation."}
      </p>

      <h3 className="set-card-title">History</h3>
      <div className="set-card">
        <label className="set-card-row">
          <span className="set-label-stack">
            <span className="set-label">Keep recent dictations</span>
            <span className="set-sublabel">
              The last {MAX_ENTRIES}, on this PC, so a paste that went missing can be recovered
            </span>
          </span>
          <input
            type="checkbox"
            className="set-switch"
            checked={dictation.save_history}
            onChange={(event) => update({ save_history: event.target.checked })}
          />
        </label>
        {entries.map((entry) => (
          <div className="set-card-row set-dict-entry" key={entry.id}>
            <span className="set-label-stack">
              <span className="set-dict-text">{entry.text}</span>
              <span className="set-sublabel">
                {when(entry.created_at)} · {entry.words} words
                {entry.polish !== "off" ? ` · polished (${entry.polish})` : ""}
              </span>
            </span>
            <div className="set-control">
              <button
                className="set-btn set-btn-quiet"
                onClick={() => copy(entry.text, "Dictation copied.")}
              >
                Copy
              </button>
              <button
                className="set-btn set-btn-quiet"
                aria-label="Delete this dictation"
                title="Delete"
                onClick={() => invoke("delete_dictation", { id: entry.id }).then(refresh)}
              >
                <span className="set-row-icon">
                  <TrashIcon />
                </span>
              </button>
            </div>
          </div>
        ))}
        {entries.length > 0 && (
          <div className="set-card-row">
            <span className="set-label-stack">
              <span className="set-label">Clear history</span>
              <span className="set-sublabel">Deletes the saved text. Your totals stay.</span>
            </span>
            <div className="set-control">
              {confirming ? (
                <>
                  <button
                    className="set-btn set-btn-danger"
                    onClick={() =>
                      invoke("clear_dictation_history").then(() => {
                        setConfirming(false);
                        refresh();
                      })
                    }
                  >
                    Delete {entries.length} dictations
                  </button>
                  <button className="set-btn set-btn-quiet" onClick={() => setConfirming(false)}>
                    Cancel
                  </button>
                </>
              ) : (
                <button className="set-btn set-btn-quiet" onClick={() => setConfirming(true)}>
                  Clear history
                </button>
              )}
            </div>
          </div>
        )}
      </div>
      <p className="set-hint">
        {dictation.save_history
          ? entries.length
            ? "Dictations are stored as plain text in Synapse's data folder."
            : "Nothing dictated yet. Your recent dictations will appear here."
          : "New dictations are not stored. Word counts above still update, without the text."}
      </p>
    </div>
  );
}
