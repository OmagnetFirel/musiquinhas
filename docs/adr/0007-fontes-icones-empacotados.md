# 0007 — Fontes e ícones empacotados no app

- **Status:** aceito
- **Data:** 2026-11-17

## Contexto

O app é offline-first, então nada pode ser carregado de CDN, nem fontes nem ícones. A identidade visual pede Fraunces nos títulos, Inter na interface e Tabler Icons.

## Decisão

- **Inter** e **Fraunces** em versão **variável**, via `@fontsource-variable/*` (SIL OFL 1.1). O Vite copia os `.woff2` para o bundle. Usamos os pesos 400, 500 e 600 da Inter e 600 e 700 da Fraunces.
- **Tabler Icons** (MIT) via `@tabler/icons-svelte`, importados um a um (`@tabler/icons-svelte/icons/<nome>`), para que só os ícones usados entrem no bundle.
- A fonte musical SMuFL (**Leland** ou **Bravura**, OFL) entra na Fase 1, junto com o Verovio.
- A CSP do Tauri bloqueia qualquer origem externa (`default-src 'self'`).

## Consequências

- Hoje as fontes somam uns 300 KB em todos os subconjuntos (latin, latin-ext, cirílico…). Na Fase 7, avaliar manter só `latin` e `latin-ext` para reduzir o instalador.
- Nenhuma requisição de rede acontece ao abrir o app.
