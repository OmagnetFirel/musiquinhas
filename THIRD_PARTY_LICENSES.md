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
| ECharts 6.1.0 (`echarts`, só os módulos usados) | Apache-2.0 | gráficos da tela Métricas |
| marked 18.2.1 | MIT | Markdown das lições de teoria |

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
| pitch-detection (+ rustfft) | MIT / Apache-2.0 | detecção de altura no modo Praticar |
| midir | MIT | entrada de instrumentos MIDI (USB e Bluetooth) no modo Praticar |
| zip | MIT | leitura de .mxl |
| quick-xml | MIT | metadados do MusicXML |
| sha2 | MIT / Apache-2.0 | hash dos arquivos importados |
| base64 | MIT / Apache-2.0 | transporte do MIDI |
| tauri-plugin-dialog | MIT / Apache-2.0 | janela de abrir arquivo |
| pdfium-render | MIT / Apache-2.0 | acesso ao PDFium |
| image | MIT / Apache-2.0 | PNG das páginas |
| ureq (+ rustls, webpki-roots) | MIT / Apache-2.0 (rustls), MPL-2.0 / CDLA-Permissive-2.0 (certificados) | download do módulo opcional |
| PDFium (binário chromium/8125, bblanchon/pdfium-binaries) | Apache-2.0 / BSD-3-Clause | renderização de PDF (texto em `pdfium/PDFIUM-LICENSE.txt`) |

## Conteúdo

| Componente | Licença | Uso |
|---|---|---|
| GeneralUser GS 2.0.3 (S. Christian Collins) | GeneralUser GS License v2.0 (uso e redistribuição livres; texto em `soundfonts/GeneralUser-GS-LICENSE.txt`) | SoundFont padrão |

A mascote Ária (pixel art em `apps/desktop/src/lib/mascot/art.ts`) é arte própria do projeto, desenhada à mão em código, sem gerador externo e sem partir de arte de terceiros. Ela segue a licença do app (AGPL-3.0-or-later). Veja o ADR 0021.

A lista completa das crates e dos pacotes npm incluídos é gerada por `pnpm licenses` (`scripts/licenses.mjs`) em `apps/desktop/src-tauri/resources/licenses/THIRD_PARTY.txt`. Ela vai no instalador e aparece em Configurações → Sobre. O `pnpm verify` falha se alguma licença ficar fora da lista permitida (veja o ADR 0017).

## Módulos opcionais (baixados pelo usuário, não vão no instalador)

| Componente | Licença | Observação |
|---|---|---|
| Audiveris 5.11.0 (com runtime Java do próprio pacote) | AGPL-3.0 (Java: GPL-2.0 com Classpath Exception) | processo separado, baixado do release oficial com SHA-256 fixo |
| Tesseract 5.5.2 + Leptonica 1.87 (extraídos dos jars JavaCPP do pacote do Audiveris) | Apache-2.0 (Tesseract), BSD-2-Clause (Leptonica) | OCR de cifras, processo separado |
| tessdata `eng.traineddata` e `por.traineddata` | Apache-2.0 | modelos do Tesseract (legacy + LSTM) |
