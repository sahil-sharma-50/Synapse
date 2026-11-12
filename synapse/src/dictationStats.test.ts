import { describe, expect, it } from "vitest";
import { formatDuration, shareText, type DictationStats } from "./dictationStats";

const stats: DictationStats = {
  words: 12480,
  sessions: 310,
  duration_ms: 5_400_000,
  words_today: 220,
  streak_days: 6,
  minutes_saved: 222,
  speaking_wpm: 139,
  recent: [],
};

describe("dictation stats", () => {
  it("words durations at the scale a person reads them", () => {
    expect(formatDuration(0.4)).toBe("0 min");
    expect(formatDuration(42)).toBe("42 min");
    expect(formatDuration(222)).toBe("3.7 hr");
    expect(formatDuration(1260)).toBe("21 hr");
  });

  it("shares only figures that exist yet", () => {
    expect(shareText(stats)).toContain(
      "12,480 words at 139 words a minute with Synapse, saving about 3.7 hr of typing.",
    );
    const fresh = shareText({ ...stats, words: 12, minutes_saved: 0, speaking_wpm: 0 });
    expect(fresh).toContain("I've dictated 12 words with Synapse. It runs offline");
  });
});
