# 0003 — Stack: Tauri 2, Svelte 5 e Rust em monorepo

- **Status:** aceito
- **Data:** 2026-11-17

## Contexto

O app precisa ser um executável nativo e leve para três sistemas, ter áudio de baixa latência e uma interface caprichada. A stack já vinha definida no briefing. Este ADR registra as versões e os ajustes feitos na hora de implementar.

## Decisão

- **Tauri 2** como shell, usando o webview do sistema (WebView2, WKWebView ou WebKitGTK).
- **Svelte 5** (runes) + **TypeScript** + **Vite 8** no front, com **Tailwind CSS 4**.
- **Monorepo** com workspace pnpm (`apps/*`) e workspace Cargo (`crates/*` + `apps/desktop/src-tauri`).
- **TypeScript fixado em 6.0.** O TypeScript 7 (o compilador nativo) ainda não é suportado pelo `svelte-check` nem pelo `typescript-eslint`.
- **Tailwind 4 com `tailwind.config.ts`** carregado via `@config`, para expor as cores semânticas como pede o guia visual.
- Testes do front com **Vitest** em ambiente `node`. O `jsdom` atual exige uma versão de Node mais nova que a 22.12.

## Consequências

- O instalador fica pequeno, porque não carrega um Chromium próprio, mas o app depende do webview de cada sistema. As diferenças de renderização entre eles precisam ser testadas, principalmente no WebKitGTK do Linux.
- Toda a lógica pesada (áudio, OMR, banco) fica em Rust. O front só apresenta e se comunica por comandos e eventos do Tauri.
- Vale revisitar o TypeScript 7 quando as ferramentas passarem a suportá-lo.
