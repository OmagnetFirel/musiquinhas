# 0011 — PDF → partitura: PDFium, classificador e Audiveris como módulo opcional

- **Status:** aceito
- **Data:** 2026-11-17

## Contexto

A Fase 2 transforma PDFs em partituras tocáveis. O corpus tem três tipos de PDF:
- partituras vetoriais exportadas do MuseScore;
- cifras raster, que são imagens de "imprimir em PDF";
- um método escaneado de 72 páginas.

O OMR (Audiveris) é AGPL, pesa ~75 MB com o Java e precisa de um modelo do Tesseract.

## Decisão

### PDFium

- Usamos o crate `pdfium-render` 0.9 com a feature `pdfium_latest`, que mira o build `chromium/8125`. O binário é o de `bblanchon/pdfium-binaries`, nessa mesma versão.
- O binário (~7,6 MB, Apache-2.0/BSD) vai empacotado no instalador como recurso. Ele **não entra no git**: `pnpm fetch:pdfium` baixa o arquivo e confere o SHA-256 publicado no release.
- O PDFium só pode ser carregado uma vez por processo. Por isso a instância é global e criada com a feature `thread_safe`.

### Classificador (heurística, `crates/import/src/classify.rs`)

- **Pautas:** cada página é renderizada a 150 dpi e o classificador procura linhas horizontais longas e finas, agrupadas em cinco com espaçamento regular.
- **Fontes musicais:** checa se o PDF embute fontes SMuFL ou de programas de notação (Leland, Bravura, MScore, MuseJazz…).
- **Imagens:** mede a área da página coberta por imagem, o que indica raster ou escaneado.
- **Regras:**
  - 8 páginas ou mais, com pautas → **livro/método**;
  - pautas ou fonte musical → **partitura**;
  - nada disso → **cifra**.
- Livros longos são amostrados: só 12 páginas, espaçadas por igual, são analisadas.
- O palpite aparece com os motivos e o usuário pode trocar o tipo.
- Resultado no corpus: **10/10 classificados corretamente**.

### Audiveris como módulo opcional, baixado pelo usuário

- O app **não** constrói um Java próprio com `jlink`. Ele usa os **pacotes oficiais do Audiveris 5.11.0**, que já trazem um runtime gerado por `jpackage`/`jlink`, e os **desempacota sem rodar instalador nenhum**:
  - Windows: `msiexec /a`, uma instalação administrativa que só copia arquivos, sem registro e sem pedir elevação;
  - macOS: monta o DMG com `hdiutil` e copia o `.app`;
  - Linux: `dpkg-deb -x` ou `ar` + `tar`.
- O resultado fica em `<dados do app>/modules/audiveris-5.11.0/`.
- **Todos os downloads são fixados por SHA-256**: os digests publicados no release do Audiveris e o hash do `eng.traineddata`. O download só começa quando o usuário clica em "Instalar módulo" e mostra o progresso. É o **único** acesso à rede do app (`apps/desktop/src-tauri/src/modules.rs`).
- **OCR:** o `eng.traineddata` vem do `tesseract-ocr/tessdata`, no commit `c2b2e0df`, porque é o modelo com suporte ao modo *legacy*. O pacote "fast" não serve. A variável `TESSDATA_PREFIX` aponta para essa pasta. O executor recusa rodar se o arquivo não existir, porque sem ele o Audiveris **perde andamentos, letras e cifras sem dar erro**.
- **Execução:** o Audiveris roda como um processo separado:
  - comando `-batch -export -output <dir> -- <entrada>`;
  - no Windows, a variante *Console* sem janela (`CREATE_NO_WINDOW`);
  - o progresso é lido das linhas `StepMonitoring` do log;
  - dá para cancelar a qualquer momento.
- **Entrada do OMR:**
  - **PDF inteiro:** vai direto para o Audiveris. Ele rasteriza a 300 dpi por conta própria e junta as várias páginas numa partitura só. Se rasterizássemos cada página, teríamos várias partituras para mesclar;
  - **Página ou recorte (livros):** o PDFium rasteriza a **300 dpi** em tons de cinza e o Audiveris recebe esse PNG.

### Revisão

- O MusicXML do OMR é guardado **intacto**. A revisão converte esse MusicXML em **MEI** (Verovio, ids estáveis), edita o MEI e salva na nova coluna `scores.mei` (migration v2). Depois disso, o player usa o MEI.
- **Correções disponíveis:** altura (por grau, recalculando o acidente da armadura em `accid.ges`), duração e ponto, acidente, apagar (a nota vira pausa, para o compasso continuar completo), inserir (a pausa vira nota, ou entra uma terça no acorde), andamento e título. Tudo tem desfazer.
- **Original lado a lado:** o PDF é copiado para `<dados do app>/originals/<sha256>.pdf`. A origem fica em `scores.origin`: arquivo, página e recorte.
- **Deduplicação:** usa o hash do arquivo mais a seleção. Recortes diferentes do mesmo livro viram partituras diferentes.

## Consequências

- O instalador base ganha ~7,6 MB por causa do PDFium. O OMR (~85 MB de download, mais 23 MB do OCR) só é baixado por quem quiser.
- O Audiveris leva cerca de 1 minuto por página, incluindo a partida da JVM. A interface mostra a etapa atual e deixa cancelar.
- Os caminhos de macOS e Linux do instalador do módulo estão escritos, mas **não foram testados**. Só o Windows foi validado nesta máquina.
- Cifras raster (Fase 3) já são reconhecidas pelo classificador, mas por enquanto o app só avisa que esse caminho ainda não existe.
- Trabalho futuro: ver o ADR 0012 sobre o importador vetorial.
