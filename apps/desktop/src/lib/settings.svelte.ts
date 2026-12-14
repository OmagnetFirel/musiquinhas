/** User preferences kept in this device (no sync needed). */
const KEY = "musiquinhas.settings";

interface Stored {
  functionColors: boolean;
  mascot: boolean;
}

const DEFAULTS: Stored = { functionColors: true, mascot: true };

function load(): Stored {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) return { ...DEFAULTS, ...(JSON.parse(raw) as Partial<Stored>) };
  } catch {
    // ignore: defaults below
  }
  return { ...DEFAULTS };
}

class Settings {
  /** Harmonic function colors on chords (always off in Practice mode). */
  functionColors = $state(load().functionColors);
  /** Ária, the animated mascot beside the score. */
  mascot = $state(load().mascot);

  setFunctionColors(on: boolean): void {
    this.functionColors = on;
    this.save();
  }

  setMascot(on: boolean): void {
    this.mascot = on;
    this.save();
  }

  private save(): void {
    const s: Stored = { functionColors: this.functionColors, mascot: this.mascot };
    try {
      localStorage.setItem(KEY, JSON.stringify(s));
    } catch {
      // storage unavailable: preference lasts for this session only
    }
  }
}

export const settings = new Settings();
