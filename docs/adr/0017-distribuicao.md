# 0017 — Distribuição: instaladores, orçamento de tamanho e desempenho, licenças

- **Status:** aceito
- **Data:** 2026-11-18

## Contexto

Fase 7. O app precisa:

- de instaladores para Windows (msi), macOS (dmg) e Linux (AppImage/deb), assinados quando possível;
- de um instalador base com **menos de 40 MB**, sem os módulos opcionais;
- de **menos de 200 MB de RAM em repouso**;
- de **abertura a frio em menos de 2 s**;
- de funcionar 100% offline depois de instalado, sem telemetria.

## Decisão

### Build

- Perfil `release` com LTO completo, `codegen-units = 1`, `strip` e `panic = "abort"`.
- O instalador inclui:
  - o executável;
  - a SoundFont GeneralUser GS;
  - o PDFium da plataforma;
  - o texto da licença AGPL;
  - o manifesto de licenças de terceiros.
- O Verovio (WASM) vai dentro do frontend.
- Audiveris e Tesseract continuam **fora** do instalador, como módulos opcionais baixados pelo usuário.
- As telas Métricas e Teoria são carregadas sob demanda: a abertura só carrega o código da biblioteca e do player.

### Medição

`scripts/measure.ps1` mede um build no Windows:

- **abertura:** o tempo do início do processo até a interface montada. A interface chama `app_ready`, e com `MUSIQUINHAS_STARTUP_PROBE` o app grava o tempo e fecha;
- **memória em repouso:** a soma da árvore de processos, incluindo os processos do WebView2, depois de 15 s parado.

### Offline e telemetria

Não há telemetria, nem atualização automática, nem verificação de rede.

- O CSP só permite `connect-src ipc:`.
- O único código de rede do app está em `modules.rs`: o download dos módulos opcionais, sempre iniciado por um clique.
- Fontes, ícones, SoundFont, PDFium, Verovio e lições estão todos dentro do instalador.

### Licenças

`scripts/licenses.mjs` lista as crates Rust (`cargo tree`, dependências normais de todas as plataformas) e os pacotes npm de produção. Ele falha se alguma licença estiver fora da lista permitida e grava `resources/licenses/THIRD_PARTY.txt`. Esse arquivo vai no instalador e aparece em Configurações → Sobre → Licenças de terceiros.

O `pnpm verify` e o workflow de release rodam a verificação.

Além de MIT, Apache, BSD, LGPL, GPL e AGPL, a árvore de dependências do Tauri e do `ureq` traz licenças que foram revisadas e aceitas:

| Licença | Crates | Observação |
|---|---|---|
| MPL-2.0 | `cssparser`, `selectors`, `dtoa-short`, `option-ext` (via Tauri/wry) | copyleft por arquivo, compatível com AGPL; sem modificações |
| Unicode-3.0 | `icu_*`, `zerovec`, `yoke`, `tinystr`… (via `url`/`idna`) | permissiva |
| ISC | `libloading`, `rustls-webpki`, `untrusted` | permissiva |
| Zlib | `foldhash` | permissiva |
| CDLA-Permissive-2.0 | `webpki-roots` (certificados raiz, via `ureq`) | permissiva, só para dados |
| 0BSD, Unlicense, CC0 | alternativas em crates com licença dupla | permissivas |

### Assinatura

Não há certificados neste momento. O workflow `release.yml` (tag `v*`) gera instaladores **não assinados** num release em rascunho.

- **macOS:** a assinatura e a notarização entram assim que os secrets `APPLE_*` existirem, pois o `tauri-action` usa essas variáveis.
- **Windows:** com um certificado de code signing, basta configurar `bundle.windows.certificateThumbprint`, ou um `signCommand` para o Azure Trusted Signing.

Sem assinatura:

- o Windows mostra o aviso do SmartScreen ("Mais informações → Executar assim mesmo");
- o macOS exige clicar com o botão direito → Abrir na primeira vez.

O README explica os dois casos.

### Ajustes para caber no orçamento

O primeiro build de release, no Windows, ficou fora de duas metas e na beirada de outra:

| | 1º build | Final | Meta |
|---|---|---|---|
| Instalador NSIS (`-setup.exe`) | 34,75 MiB | 34,2 MiB (35,8 MB) | < 40 MB |
| Instalador MSI | 38,64 MiB (40,5 MB) | 37,7 MiB (39,6 MB) | < 40 MB |
| Executável | 12,7 MB | 10,1 MB | — |
| Memória privada em repouso (árvore inteira) | 398 MB | **179 MB** | < 200 MB |
| Abertura (mediana de 5) | — | **1,66 s** (de 1,61 a 2,05 s) | < 2 s |

O que mudou:

1. **`opt-level = "s"`** no release, exceto nos caminhos de tempo real (`musiquinhas-audio`, `musiquinhas-practice`, `rustysynth`, `pitch-detection`, `rustfft`), que continuam em `3`. O executável perdeu 2,6 MB.
2. **Verovio sob demanda:** o worker não é mais aquecido na abertura, e é encerrado depois de 60 s sem trabalho. As páginas já desenhadas ficam no DOM. Isso tirou cerca de 150 MB do processo de renderização. O custo é cerca de 1 s a mais no primeiro desenho depois de uma pausa longa.
3. **Áudio sob demanda:** a engine, com os 32 MB de amostras da SoundFont, só é iniciada ao entrar numa tela que toca algo (Player, Praticar, Cifra, Teoria, Configurações), pelo comando `audio_warmup`, ou no primeiro uso. Isso tirou cerca de 35 MB do repouso. O primeiro som não atrasa, porque o aquecimento começa ao abrir a tela.
4. Os instaladores passaram a sair em **PT-BR** (`wix.language = pt-BR`, NSIS `PortugueseBR`). O NSIS instala por usuário, sem pedir administrador.

O piso do instalador é a SoundFont. São amostras PCM, que quase não comprimem: 29 MB com deflate e 27 MB com xz. Trocá-la por uma SF3 (Vorbis) exigiria um decodificador que o `rustysynth` não tem. Fica como opção futura, se o orçamento apertar.

## Consequências

- **Windows** (esta máquina): todas as metas atendidas e medidas com `scripts/measure.ps1`. A abertura é dominada pela criação do WebView2, cerca de 1,2 s do início do processo até a página começar a carregar. Uma abertura realmente a frio, logo depois de ligar o computador, pode ser mais lenta. A primeira execução depois do build levou 2,05 s.
- **macOS e Linux:** os instaladores são gerados pelo `release.yml`, mas tamanho, memória e abertura ainda não foram medidos nesses sistemas.
- **Assinatura:** pendente de certificados.
- **Medição de memória:** a memória privada da árvore é a métrica do orçamento. O working set soma páginas compartilhadas entre os processos do WebView2 e chega a cerca de 360 MB, o que superestima o uso real.
