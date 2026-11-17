# 0010 — Renderização com Verovio num Web Worker

- **Status:** aceito
- **Data:** 2026-11-17

## Contexto

A partitura precisa aparecer em menos de 300 ms (2 páginas), com cursor sincronizado ao áudio e notas destacadas. O Verovio (LGPL-3.0) gera SVG, MIDI e um *timemap* que liga cada instante às notas.

## Decisão

- O pacote npm `verovio@6.4.1` (`verovio/wasm` + `verovio/esm`) roda num **Web Worker** (`src/lib/verovio/worker.ts`), então a diagramação nunca trava a interface.
- **Aquecimento:** quando o app abre, o worker carrega uma partitura mínima. Isso aquece o JIT e as tabelas de fonte, e a primeira partitura de verdade já sai rápida.
- **Saída em etapas:** primeiro a página 1, depois as demais, e por último o MIDI e o timemap. A interface pinta assim que cada página chega.
- **Fonte musical:** Leland (padrão do MuseScore), que já vem dentro do Verovio.
- **Sincronização:** o timemap e o MIDI do Verovio já **expandem ritornelos e casas de 1ª/2ª**. Assim, a posição em semínimas (`qstamp`) e o tick do MIDI dividido por `ppq` crescem juntos, e o cursor é calculado por busca binária no timemap.
- Com `svgHtml5`, os ids dos elementos ficam em `data-id`. A interface indexa esses elementos uma vez a cada render.
- **Transposição:** a engine transpõe o áudio na hora. A partitura é redesenhada com `transpose: "+N"`, e o Verovio reescreve a armadura e a grafia das notas. O MIDI vem sempre da partitura sem transposição, para não somar duas transposições.
- **Cores:** o SVG traz `color="black"`. O CSS sobrescreve com `--ink`, e as notas que estão tocando ficam em `--brand`, o que funciona nos dois temas.

## Consequências

- **Medido:** a partitura de teste de 2 páginas (32 compassos, 3 pautas) leva **159–264 ms** depois do aquecimento no V8 do Node (`render.bench.test.ts`) e cerca de 230 ms no Chromium.
- O worker pesa cerca de 8,3 MB, porque o WASM vem embutido no JavaScript. Ele só é carregado uma vez.
- A licença LGPL-3.0 é compatível com AGPL-3.0, e o Verovio é usado sem modificações.
- Partituras muito longas (dezenas de páginas) vão precisar de virtualização na Fase 2, renderizando só as páginas visíveis.
