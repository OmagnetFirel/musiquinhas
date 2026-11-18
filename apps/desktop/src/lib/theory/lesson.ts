/**
 * Lesson format (content/theory/*.md, documented in CONTRIBUTING.md):
 *
 * - YAML-like frontmatter between `---` lines: `titulo`, `resumo`, `nivel`, `ordem`,
 *   `duracao` (minutes), `tags: [a, b]`, `pre_requisitos: [id]`.
 * - Markdown body. Raw HTML is not allowed (it is shown as text).
 * - Interactive components are fenced blocks whose language is a component name, with
 *   options in the info string and free text in the body:
 *
 *       ```teclado notas="C4 E4 G4" funcao=tonica
 *       ```
 */
import { Marked } from "marked";

export type Level = "iniciante" | "intermediario" | "avancado";

export interface LessonMeta {
  id: string;
  titulo: string;
  resumo: string;
  nivel: Level;
  ordem: number;
  duracao: number;
  tags: string[];
  pre_requisitos: string[];
}

export type Segment =
  | { kind: "md"; html: string }
  | { kind: "component"; name: string; props: Record<string, string>; body: string };

export interface Lesson extends LessonMeta {
  segments: Segment[];
}

/** Components and the options each one accepts (the linter test checks lessons against it). */
export const COMPONENTS: Record<string, readonly string[]> = {
  teclado: ["notas", "de", "ate", "funcao", "rotulos", "instrumento", "legenda"],
  pauta: ["instrumento", "legenda"],
  intervalos: ["raiz", "modo", "lista", "instrumento"],
  "circulo-de-quintas": ["tom"],
  "campo-harmonico": ["tom", "tetrades", "instrumento"],
  progressao: ["tom", "graus", "bpm", "tempos", "instrumento", "legenda"],
  "linha-do-tempo": [],
};

export const LEVEL_LABEL: Record<Level, string> = {
  iniciante: "Iniciante",
  intermediario: "Intermediário",
  avancado: "Avançado",
};

export interface Frontmatter {
  data: Record<string, string | string[]>;
  body: string;
}

export function parseFrontmatter(src: string): Frontmatter {
  const text = (src.charCodeAt(0) === 0xfeff ? src.slice(1) : src).replace(/\r\n/g, "\n");
  const m = /^---\n([\s\S]*?)\n---\n?/.exec(text);
  if (!m) return { data: {}, body: text };
  const data: Record<string, string | string[]> = {};
  for (const line of m[1]!.split("\n")) {
    const kv = /^([\w-]+):\s*(.*)$/.exec(line.trim());
    if (!kv) continue;
    const value = kv[2]!.trim();
    const list = /^\[(.*)\]$/.exec(value);
    data[kv[1]!] = list
      ? list[1]!
          .split(",")
          .map((x) => unquote(x.trim()))
          .filter(Boolean)
      : unquote(value);
  }
  return { data, body: text.slice(m[0].length) };
}

function unquote(s: string): string {
  return /^(["']).*\1$/.test(s) ? s.slice(1, -1) : s;
}

/** `key=value key="quoted value"` → record. */
export function parseOptions(info: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of info.matchAll(/([\w-]+)=("([^"]*)"|'([^']*)'|(\S+))/g)) {
    out[m[1]!] = m[3] ?? m[4] ?? m[5] ?? "";
  }
  return out;
}

const escapeHtml = (s: string) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

const marked = new Marked({
  gfm: true,
  renderer: {
    // Lessons are community content: raw HTML is displayed, never interpreted.
    html: ({ text }) => escapeHtml(text),
  },
});

/** Splits the body into Markdown and component segments. */
export function segments(body: string): Segment[] {
  const out: Segment[] = [];
  const fence = /^```([\w-]+)([^\n]*)\n([\s\S]*?)^```[ \t]*$/gm;
  let last = 0;
  const pushMd = (md: string) => {
    if (md.trim()) out.push({ kind: "md", html: marked.parse(md) as string });
  };
  for (const m of body.matchAll(fence)) {
    const name = m[1]!;
    if (!(name in COMPONENTS)) continue; // an ordinary code block
    pushMd(body.slice(last, m.index));
    out.push({
      kind: "component",
      name,
      props: parseOptions(m[2] ?? ""),
      body: (m[3] ?? "").replace(/\n$/, ""),
    });
    last = m.index + m[0].length;
  }
  pushMd(body.slice(last));
  return out;
}

const str = (v: string | string[] | undefined, d = ""): string => (typeof v === "string" ? v : d);
const list = (v: string | string[] | undefined): string[] =>
  Array.isArray(v) ? v : typeof v === "string" && v ? [v] : [];

/** `01-notas-e-pauta.md` → `notas-e-pauta`. */
export function lessonId(path: string): string {
  const file = path.split("/").pop() ?? path;
  return file.replace(/\.md$/, "").replace(/^\d+-/, "");
}

export function parseLesson(path: string, src: string): Lesson {
  const { data, body } = parseFrontmatter(src);
  const nivel = str(data.nivel, "iniciante") as Level;
  return {
    id: lessonId(path),
    titulo: str(data.titulo, lessonId(path)),
    resumo: str(data.resumo),
    nivel: nivel in LEVEL_LABEL ? nivel : "iniciante",
    ordem: Number(str(data.ordem, "99")) || 99,
    duracao: Number(str(data.duracao, "0")) || 0,
    tags: list(data.tags),
    pre_requisitos: list(data.pre_requisitos),
    segments: segments(body),
  };
}

const files = import.meta.glob("../../../../../content/theory/[0-9]*.md", {
  query: "?raw",
  import: "default",
  eager: true,
}) as Record<string, string>;

/** Every lesson bundled with the app, in reading order. */
export const LESSONS: Lesson[] = Object.entries(files)
  .map(([path, src]) => parseLesson(path, src))
  .sort((a, b) => a.ordem - b.ordem || a.titulo.localeCompare(b.titulo));
