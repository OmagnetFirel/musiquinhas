export const ptBR = {
  app: { name: "Musiquinhas", tagline: "Leia, toque e pratique suas partituras" },
  nav: {
    library: "Biblioteca",
    import: "Importar",
    review: "Revisão",
    player: "Player",
    practice: "Praticar",
    metrics: "Métricas",
    theory: "Teoria",
    settings: "Configurações",
  },
  theme: {
    label: "Tema",
    system: "Seguir o sistema",
    light: "Claro",
    dark: "Escuro",
  },
  library: {
    title: "Biblioteca",
    empty: "Sua biblioteca está vazia",
    emptyHint: "Importe um PDF ou um arquivo MusicXML para começar",
    importAction: "Importar partitura",
    count: "{n} partituras",
    reviewed: "Revisada",
    needsReview: "Revisar",
  },
  placeholder: {
    comingIn: "Chega na fase {phase}",
  },
  screens: {
    import: "PDF, MusicXML ou cifra. O app identifica o tipo e você confirma",
    review: "Original lado a lado com a partitura reconhecida, para corrigir rápido",
    player: "Toque em qualquer instrumento, mude o andamento e repita trechos",
    practice: "Toque junto: o app acompanha você e marca acertos e erros",
    metrics: "Seu progresso em marcos, sem cobrar dias seguidos",
    theory: "Lições de teoria e história, com exemplos que tocam",
    settings: "Áudio, SoundFonts, módulos opcionais e aparência",
  },
  player: {
    play: "Tocar",
    pause: "Pausar",
    restart: "Voltar ao início",
    loop: "Repetir trecho",
    metronome: "Metrônomo",
    noScore: "Nenhuma partitura aberta",
  },
  status: {
    storageReady: "Banco de dados pronto",
    storageError: "Falha ao abrir o banco de dados",
    version: "Versão {v}",
  },
} as const;

type Widen<T> = { [K in keyof T]: T[K] extends string ? string : Widen<T[K]> };
export type Messages = Widen<typeof ptBR>;
