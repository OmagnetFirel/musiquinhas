/**
 * Hand selection for parts written on more than one staff (piano, organ, harp): practice the
 * upper staff (right hand), the lower one (left hand) or both. The app keeps playing the
 * staves that are not practiced.
 */

export type Hand = "both" | "upper" | "lower";

export interface HandSelection {
  /** Staff numbers whose notes are judged. */
  staves: string[];
  /** Engine tracks muted while practicing (the musician plays them). */
  tracks: number[];
}

/**
 * `staves` and `tracks` are in score order: Verovio's MIDI has one track per staff, top to
 * bottom. When the counts disagree the mapping is unknown, so the whole part is practiced.
 */
export function selectHand(staves: string[], tracks: number[], hand: Hand): HandSelection {
  if (hand === "both" || staves.length < 2 || staves.length !== tracks.length) {
    return { staves, tracks };
  }
  const i = hand === "upper" ? 0 : staves.length - 1;
  return { staves: [staves[i]!], tracks: [tracks[i]!] };
}

/** Whether a part offers the hand choice (more than one staff/track). */
export function hasHands(tracks: number[]): boolean {
  return tracks.length >= 2;
}
