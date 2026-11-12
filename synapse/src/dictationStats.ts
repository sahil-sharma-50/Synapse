// Pure helpers for the Dictation page: how totals are worded, and what the
// shareable summary says. Kept out of the component so they can be tested.

export interface DictationStats {
  words: number;
  sessions: number;
  duration_ms: number;
  words_today: number;
  streak_days: number;
  minutes_saved: number;
  speaking_wpm: number;
  recent: { day: string; words: number }[];
}

export interface DictationEntry {
  id: number;
  created_at: number;
  text: string;
  words: number;
  polish: string;
}

export const SITE_URL = "https://sahil-sharma-50.github.io/Synapse/";

export const POLISH_STYLES = [
  { id: "off", label: "Off", detail: "Paste exactly what the offline clean-up produces" },
  { id: "clean", label: "Clean", detail: "Fix punctuation, false starts and self-corrections" },
  { id: "email", label: "Email", detail: "Rewrite as a clear, polite email body" },
  { id: "message", label: "Message", detail: "Rewrite as a short, casual chat message" },
  { id: "notes", label: "Notes", detail: "Rewrite as concise bullet notes" },
] as const;

export type PolishStyle = (typeof POLISH_STYLES)[number]["id"];

export function formatDuration(minutes: number): string {
  if (minutes < 1) return "0 min";
  if (minutes < 60) return `${Math.round(minutes)} min`;
  const hours = minutes / 60;
  return `${hours >= 10 ? Math.round(hours) : Math.round(hours * 10) / 10} hr`;
}

export function shareText(stats: DictationStats): string {
  const words = stats.words.toLocaleString("en-US");
  const pace = stats.speaking_wpm > 0 ? ` at ${stats.speaking_wpm} words a minute` : "";
  const saved =
    stats.minutes_saved >= 1
      ? `, saving about ${formatDuration(stats.minutes_saved)} of typing`
      : "";
  return `I've dictated ${words} words${pace} with Synapse${saved}. It runs offline on my own PC. ${SITE_URL}`;
}
