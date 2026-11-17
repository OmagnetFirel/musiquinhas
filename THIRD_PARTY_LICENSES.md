# Licenças de terceiros

Componentes **empacotados** no app (vão para o instalador). Dependências apenas de desenvolvimento ficam de fora. Atualize esta lista ao adicionar qualquer componente distribuído.

## Interface

| Componente | Licença | Uso |
|---|---|---|
| Svelte | MIT | framework de interface |
| @tauri-apps/api | MIT / Apache-2.0 | ponte com o backend |
| Tabler Icons (`@tabler/icons-svelte`) | MIT | ícones |
| Inter (`@fontsource-variable/inter`) | SIL OFL 1.1 | fonte de interface |
| Fraunces (`@fontsource-variable/fraunces`) | SIL OFL 1.1 | fonte de títulos |
| Tailwind CSS (CSS gerado) | MIT | estilos |
| Verovio 6.4.1 (`verovio`, WASM, inclui a fonte Leland OFL) | LGPL-3.0 | renderização da partitura, MIDI e timemap |
| @tauri-apps/plugin-dialog | MIT / Apache-2.0 | janela de abrir arquivo |

## Backend (Rust)

| Componente | Licença | Uso |
|---|---|---|
| Tauri 2 | MIT / Apache-2.0 | shell desktop |
| rusqlite | MIT | acesso ao SQLite |
| SQLite (via `rusqlite/bundled`) | Domínio público | banco local |
| serde, serde_json | MIT / Apache-2.0 | serialização |
| uuid | MIT / Apache-2.0 | identificadores |
| chrono | MIT / Apache-2.0 | datas |
| thiserror | MIT / Apache-2.0 | erros |
| rustysynth | MIT | synth de SoundFont |
| cpal | Apache-2.0 | saída de áudio |
| rtrb | MIT / Apache-2.0 | filas sem lock para a thread de áudio |
| zip | MIT | leitura de .mxl |
| quick-xml | MIT | metadados do MusicXML |
| sha2 | MIT / Apache-2.0 | hash dos arquivos importados |
| base64 | MIT / Apache-2.0 | transporte do MIDI |
| tauri-plugin-dialog | MIT / Apache-2.0 | janela de abrir arquivo |

## Conteúdo

| Componente | Licença | Uso |
|---|---|---|
| GeneralUser GS 2.0.3 (S. Christian Collins) | GeneralUser GS License v2.0 (uso e redistribuição livres; texto em `soundfonts/GeneralUser-GS-LICENSE.txt`) | SoundFont padrão |

A lista completa de crates transitivas será gerada com `cargo about` na Fase 7.

## Previstos (fases futuras)

| Componente | Licença | Fase | Observação |
|---|---|---|---|
| ECharts | Apache-2.0 | 5 | |
| pitch-detection | MIT | 4 | |
| PDFium (pdfium-render) | Apache-2.0 / BSD | 2 | binário empacotado |
| Audiveris | AGPL-3.0 | 2 | módulo opcional, processo separado |
| Tesseract | Apache-2.0 | 2–3 | módulo opcional |
