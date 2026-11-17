/** General MIDI programs offered in the instrument picker (0-based program numbers). */
export interface InstrumentOption {
  program: number;
  name: string;
  group: string;
}

export const INSTRUMENTS: InstrumentOption[] = [
  { group: "Teclados", program: 0, name: "Piano" },
  { group: "Teclados", program: 1, name: "Piano brilhante" },
  { group: "Teclados", program: 4, name: "Piano elétrico" },
  { group: "Teclados", program: 6, name: "Cravo" },
  { group: "Teclados", program: 8, name: "Celesta" },
  { group: "Teclados", program: 19, name: "Órgão de tubos" },
  { group: "Teclados", program: 16, name: "Órgão" },
  { group: "Teclados", program: 21, name: "Acordeão" },
  { group: "Percussão", program: 11, name: "Vibrafone" },
  { group: "Percussão", program: 12, name: "Marimba" },
  { group: "Percussão", program: 13, name: "Xilofone" },
  { group: "Cordas dedilhadas", program: 24, name: "Violão (náilon)" },
  { group: "Cordas dedilhadas", program: 25, name: "Violão (aço)" },
  { group: "Cordas dedilhadas", program: 26, name: "Guitarra jazz" },
  { group: "Cordas dedilhadas", program: 27, name: "Guitarra limpa" },
  { group: "Cordas dedilhadas", program: 32, name: "Baixo acústico" },
  { group: "Cordas dedilhadas", program: 33, name: "Baixo elétrico" },
  { group: "Cordas dedilhadas", program: 46, name: "Harpa" },
  { group: "Cordas friccionadas", program: 40, name: "Violino" },
  { group: "Cordas friccionadas", program: 41, name: "Viola" },
  { group: "Cordas friccionadas", program: 42, name: "Violoncelo" },
  { group: "Cordas friccionadas", program: 43, name: "Contrabaixo" },
  { group: "Cordas friccionadas", program: 48, name: "Orquestra de cordas" },
  { group: "Vozes", program: 52, name: "Coro (aah)" },
  { group: "Vozes", program: 53, name: "Voz (ooh)" },
  { group: "Madeiras", program: 72, name: "Flautim" },
  { group: "Madeiras", program: 73, name: "Flauta" },
  { group: "Madeiras", program: 74, name: "Flauta doce" },
  { group: "Madeiras", program: 68, name: "Oboé" },
  { group: "Madeiras", program: 71, name: "Clarinete" },
  { group: "Madeiras", program: 70, name: "Fagote" },
  { group: "Madeiras", program: 64, name: "Sax soprano" },
  { group: "Madeiras", program: 65, name: "Sax alto" },
  { group: "Madeiras", program: 66, name: "Sax tenor" },
  { group: "Madeiras", program: 67, name: "Sax barítono" },
  { group: "Madeiras", program: 22, name: "Gaita" },
  { group: "Metais", program: 56, name: "Trompete" },
  { group: "Metais", program: 57, name: "Trombone" },
  { group: "Metais", program: 58, name: "Tuba" },
  { group: "Metais", program: 60, name: "Trompa" },
];

export function instrumentName(program: number): string {
  return INSTRUMENTS.find((i) => i.program === program)?.name ?? `Programa ${program + 1}`;
}

export const INSTRUMENT_GROUPS = [...new Set(INSTRUMENTS.map((i) => i.group))];
