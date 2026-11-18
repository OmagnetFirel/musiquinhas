/** User preferences kept in this device (no sync needed). */
const KEY = "musiquinhas.settings";

interface Stored {
  functionColors: boolean;
}

function load(): Stored {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) return { functionColors: true, ...(JSON.parse(raw) as Partial<Stored>) };
  } catch {
    // ignore: defaults below
  }
  return { functionColors: true };
}

class Settings {
  /** Harmonic function colors on chords (always off in Practice mode). */
  functionColors = $state(load().functionColors);

  setFunctionColors(on: boolean): void {
    this.functionColors = on;
    try {
      localStorage.setItem(KEY, JSON.stringify({ functionColors: on }));
    } catch {
      // storage unavailable: preference lasts for this session only
    }
  }
}

export const settings = new Settings();
