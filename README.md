# Musiquinhas

App desktop **aberto e gratuito** que lê uma partitura em PDF e a toca em qualquer instrumento, acompanha você enquanto pratica e mostra a sua evolução. Funciona 100% offline.

> Estado atual: **Fase 6 — Teoria e história.** O app lê partituras em PDF e cifras, toca em qualquer instrumento, acompanha você no modo Praticar e mostra sua evolução em Métricas. A tela Teoria tem seis lições com teclado, pauta, intervalos, círculo de quintas e campo harmônico, todos interativos e com exemplos que tocam.

## Princípios

- **Open source** (AGPL-3.0-or-later) e sem telemetria.
- **Offline-first.** A internet só é usada para baixar módulos opcionais, sempre por iniciativa sua.
- **Executável nativo** para Windows, macOS e Linux (Tauri 2).

## Instalando

Baixe o instalador da sua plataforma na página de releases do projeto:

| Sistema | Arquivo |
|---|---|
| Windows 10/11 | `Musiquinhas_x.y.z_x64-setup.exe` (recomendado) ou `.msi` |
| macOS (Apple Silicon ou Intel) | `Musiquinhas_x.y.z_aarch64.dmg` ou `_x64.dmg` |
| Linux | `.AppImage` (qualquer distribuição) ou `.deb` (Debian/Ubuntu) |

Depois de instalado, o app funciona **sem internet**. O reconhecimento de partituras escaneadas (Audiveris) e o de cifras (Tesseract) são módulos opcionais, baixados em Configurações só se você quiser.

Enquanto os instaladores não forem assinados digitalmente:

- **Windows:** o SmartScreen pode avisar que o app não é reconhecido. Clique em **Mais informações → Executar assim mesmo**.
- **macOS:** na primeira vez, clique no app com o botão direito e escolha **Abrir**.

### Gerando os instaladores

```bash
pnpm fetch:resources
pnpm tauri build
```

Os instaladores ficam em `target/release/bundle/`. Para gerar os das três plataformas, crie uma tag `v*`: o workflow `release.yml` compila tudo e publica um release em rascunho. No Windows, `scripts/measure.ps1` mede a abertura e a memória em repouso do build.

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
crates/audio        engine de áudio (sequenciador, synth, metrônomo, microfone, MIDI)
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
