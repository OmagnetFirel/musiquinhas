# 0023 — Importador vetorial de PDFs de programas de partitura

- **Status:** aceito (implementa a proposta do ADR 0012)
- **Data:** 2026-11-20

## Contexto

Os PDFs exportados do MuseScore 3 e 4 trazem a partitura inteira em forma vetorial. Cada cabeça de nota, pausa, clave, acidente e dígito de compasso é um glifo de fonte SMuFL (Leland, Bravura, MuseJazz…) com código e posição exatos. As linhas de pauta, hastes e barras de compasso são traços, as barras de colcheia são quadriláteros preenchidos e as ligaduras são curvas preenchidas.

O OMR (Audiveris) rasteriza a página e adivinha tudo de novo. No lead sheet "The World We Knew" isso custou o 12/8, uma oitava inteira e pontos de aumento.

## Decisão

Ler esses PDFs direto dos objetos, via PDFium, que já está no app. O código fica em `crates/import/src/vector/`:

1. **Extração** (`mod.rs`, a única parte que fala com o PDFium): glifos, caracteres de texto, traços e formas da página.
   - O texto é lido objeto por objeto. A camada de texto do PDFium descarta um caractere que sobrepõe outro idêntico, porque o toma por "negrito falso". Com isso some o "4" de baixo do 4/4 e uma cabeça de nota a cada intervalo de segunda.
   - O objeto descartado volta com texto vazio, mas com a caixa do gêmeo. Ele recupera o texto do vizinho de mesma fonte, tamanho e caixa que o sobrepõe. Espaços têm caixa vazia e são ignorados.
2. **Reconhecimento** (`recognize.rs`, puro e testável sem PDF), em ordem:
   - pautas: cinco traços horizontais equidistantes, emendando os pedaços por compasso;
   - sistemas: pautas unidas por barra ou chave;
   - barras de compasso, ritornelos e casas de 1ª/2ª;
   - acordes: cabeças agrupadas pela haste. A figura vem da cabeça, das bandeirolas, das barras empilhadas e dos pontos;
   - vozes: a leitura que fecha o compasso, entre uma voz, duas pelas hastes ou colunas de tempo;
   - alturas: clave, armadura (sequência de acidentes na ordem dos sustenidos ou bemóis), acidentes da nota, memória do compasso e 8va;
   - ligaduras, quiálteras, cifras, letra e andamento.
3. **Escrita** (`write.rs`): MusicXML 4.0. Daí em diante segue o pipeline de sempre (revisão, player, prática, acompanhamento pelas cifras).

**Detalhes das cifras:**
- Cifras coladas ("Am7B7") são separadas na letra da fundamental, de modo que cada pedaço seja uma cifra válida.
- Extensões elevadas viram parênteses quando necessário ("EΔ7" + "♯11").
- Os glifos privados da fonte MuseJazz Text são traduzidos: U+E18A → Δ, U+E10C → ♯, U+E10D → ♭.

**Na importação:**
- O vetorial roda primeiro, em milissegundos.
- Ele é mantido se pelo menos 80% dos compassos fecharem, ou sempre que o módulo de OMR não estiver instalado.
- Caso contrário, cai no Audiveris.
- PDFs com fonte SMuFL não exigem mais o módulo de reconhecimento.

## Consequências

- **Corpus** (`pnpm test:corpus`, coluna "vetorial"): nos 5 PDFs do MuseScore 4, todos os compassos fecham e conferem com o esperado: número de compassos, pautas, armadura, fórmulas (incluindo 4/4 → 5/4 → 4/4), andamento, ritornelos, casas e as 31 cifras do lead sheet. Cada PDF leva de 50 a 90 ms, contra cerca de 1 min por página no OMR.
- **Teste rápido** `vector_reads_notation_program_pdfs`: roda sem `--ignored` e impede regressões.
- **Ainda passam pelo OMR:**
  - PDFs do MuseScore 2 (fonte "MScore", com mapeamento próprio fora do SMuFL), como swan-lake e bella-ciao;
  - escaneados;
  - impressões em imagem.
- **Não lidos ainda:** notas de enfeite, D.C./D.S./Coda, quiálteras em colchete sem número e pautas cruzadas (barra de colcheia entre as duas mãos). Compassos com problema continuam marcados na revisão.
- **Diagnóstico:** `cargo run -p musiquinhas-import --example vector_convert -- arquivo.pdf --measures` lista os compassos que não fecham.
