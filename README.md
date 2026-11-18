# Musiquinhas

App desktop **aberto e gratuito** que lê uma partitura em PDF e a toca em qualquer instrumento, acompanha você enquanto pratica e mostra a sua evolução. Funciona 100% offline.

> Estado atual: **Fase 5 — Métricas.** Além do player, da leitura de PDFs, das cifras e do modo Praticar (que ouve você pelo microfone e marca cada nota), a tela Métricas mostra seu ano de prática num mapa de calor, o tempo por semana e por música, a curva de andamento de cada peça, a precisão por trecho e os marcos de progresso, sem cobrar dias seguidos.

## Princípios

- **Open source** (AGPL-3.0-or-later) e sem telemetria.
- **Offline-first.** A internet só é usada para baixar módulos opcionais, sempre por iniciativa sua.
- **Executável nativo** para Windows, macOS e Linux (Tauri 2).

## Rodando localmente

Pré-requisitos:

- [Rust](https://rustup.rs) stable (no Windows, com as ferramentas de build C++ do Visual Studio)
- Node.js 22 e pnpm 10
- Windows: WebView2 (já vem no Windows 11). Linux: `libwebkit2gtk-4.1-dev`, `librsvg2-dev`, `libasound2-dev`

```bash
pnpm install
pnpm fetch:resources   # SoundFont (32 MB) e PDFium (4 MB), uma vez
pnpm tauri dev
```

Checks (os mesmos do CI):

```bash
pnpm verify
```

## Estrutura

```
apps/desktop        Tauri 2 (src-tauri em Rust) + interface Svelte 5
crates/core         domínio puro: modelos e regras, sem I/O
crates/audio        engine de áudio (sequenciador, synth, metrônomo, microfone)
crates/import       importação: MusicXML, PDF → OMR, cifra → OCR
crates/storage      SQLite, migrations, repositórios
crates/practice     sessões de prática e métricas
content/theory      lições em Markdown
sidecars            empacotamento de Audiveris, Tesseract e PDFium
fixtures            corpus de teste (os PDFs ficam fora do git)
docs/adr            decisões de arquitetura
```

## Documentação

- Decisões de arquitetura: [`docs/adr/`](docs/adr/)
- Como contribuir: [`CONTRIBUTING.md`](CONTRIBUTING.md)
- Licenças de terceiros: [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md)

## Licença

[GNU AGPL-3.0-or-later](LICENSE).
