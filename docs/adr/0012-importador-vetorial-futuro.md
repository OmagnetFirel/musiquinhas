# 0012 — Trabalho futuro: importador "vetorial" de PDFs com fontes SMuFL

- **Status:** proposto (não implementar agora)
- **Data:** 2026-11-17

## Contexto

Os PDFs exportados do MuseScore (6 dos 7 vetoriais do corpus) embutem fontes musicais SMuFL: Leland, Bravura, MScore e MuseJazz. O classificador já as detecta (ADR 0011). Nesses arquivos, cada cabeça de nota, clave, pausa ou acidente é um **glifo de texto** com código Unicode SMuFL conhecido e posição exata. As linhas de pauta, hastes e barras são *paths* vetoriais.

O OMR por imagem joga essa informação fora: rasteriza a página e tenta reconhecer os símbolos de novo. Os erros de referência (dedilhado lido como tercina, 12/8 não reconhecido em fonte jazz, andamentos perdidos) vêm justamente daí.

## Proposta

Criar um importador que lê direto os objetos do PDF via PDFium:

1. Extrair os glifos SMuFL (code point, posição e tamanho) e os textos comuns (andamento, letra, cifras, dedilhado), separados pela fonte.
2. Reconstruir pautas e sistemas a partir dos paths horizontais, e compassos a partir das barras.
3. Mapear os glifos para símbolos: cabeças, figuras pelas bandeirolas e barras, acidentes, pausas, claves, armaduras e fórmulas de compasso (em SMuFL, os dígitos de compasso são glifos próprios, o que torna o 12/8 trivial).
4. Ligar texto a símbolo pela posição: o dedilhado fica junto da nota e nunca vira tercina, e as cifras ficam acima da pauta.
5. Gerar MusicXML e reaproveitar todo o resto do pipeline: revisão, player e relatório de acurácia.

## Consequências esperadas

- Acerto próximo de 100% nos PDFs do MuseScore, sem Java, sem OCR e em milissegundos.
- O Audiveris continua necessário para raster e escaneados.
- O relatório de acurácia (`pnpm test:corpus`) serve de régua para comparar os dois caminhos.
