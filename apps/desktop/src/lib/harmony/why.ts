/**
 * "Why this chord?" in words: turns the harmonizer's codes (degree, function, supporting
 * notes, motion, substitution) into PT-BR sentences. Pure, so it is unit-tested.
 */
import { t, type MessageKey } from "../i18n";
import type { HarmonyWhy } from "../ipc";
import { transposeSymbol } from "../music/chords";

export interface WhyText {
  /** "V7 em C". */
  degree: string | null;
  function: string | null;
  relation: string | null;
  /** "Sol (fundamental) 40%, Si (terça) 25%". */
  support: { name: string; role: string; pct: number }[];
  fit: string | null;
  motion: string | null;
  substitution: string | null;
}

/** Explanation of a chord; `semis` transposes every name shown. */
export function explain(why: HarmonyWhy | undefined, semis = 0): WhyText {
  const tr = (s: string) => transposeSymbol(s, semis);
  if (!why) {
    return {
      degree: null,
      function: null,
      relation: null,
      support: [],
      fit: null,
      motion: null,
      substitution: null,
    };
  }
  const key = why.key ? tr(why.key) : "";
  let substitution: string | null = null;
  const s = why.substitution;
  if (s) {
    const vars: Record<string, string> = {};
    if ("from" in s) vars.from = tr(s.from);
    if ("target" in s) vars.target = tr(s.target);
    if ("to" in s) vars.to = tr(s.to);
    substitution = t(`harmony.subs.${s.kind}` as MessageKey, vars);
  }
  return {
    degree:
      why.degree && why.degree !== "?" ? t("harmony.degreeIn", { degree: why.degree, key }) : null,
    function: why.function ? t(`harmony.functions.${why.function}` as MessageKey) : null,
    relation: why.relation ? t(`harmony.relations.${why.relation}` as MessageKey) : null,
    support: why.support.map((x) => ({
      name: tr(x.name),
      role: t(`harmony.roles.${x.role}` as MessageKey),
      pct: Math.round(x.share * 100),
    })),
    fit:
      why.fit < 0
        ? null
        : why.support.length
          ? t("harmony.fit", { pct: Math.round(why.fit * 100) })
          : t("harmony.fitEmpty"),
    motion: why.motion ? t(`harmony.motions.${why.motion}` as MessageKey) : null,
    substitution,
  };
}
