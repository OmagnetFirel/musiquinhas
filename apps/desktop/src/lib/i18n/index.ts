import { ptBR, type Messages } from "./pt-BR";

/**
 * Minimal i18n seam. PT-BR is the only locale for now; adding one means adding
 * a file that satisfies `Messages` and registering it here.
 */
const locales: Record<string, Messages> = { "pt-BR": ptBR };
let current: Messages = ptBR;

export function setLocale(tag: string): void {
  current = locales[tag] ?? ptBR;
}

type Path<T, P extends string = ""> = {
  [K in keyof T & string]: T[K] extends string ? `${P}${K}` : Path<T[K], `${P}${K}.`>;
}[keyof T & string];

export type MessageKey = Path<Messages>;

export function t(key: MessageKey, vars: Record<string, string | number> = {}): string {
  let node: unknown = current;
  for (const part of key.split(".")) {
    node = (node as Record<string, unknown> | undefined)?.[part];
  }
  const text = typeof node === "string" ? node : key;
  return text.replace(/\{(\w+)\}/g, (_, k: string) => String(vars[k] ?? `{${k}}`));
}
