# 0006 — Tokens de design e cores semânticas

- **Status:** aceito
- **Data:** 2026-11-17

## Contexto

A identidade visual ("sala de concerto à noite") traz uma paleta já validada quanto a contraste e daltonismo (protanopia, deuteranopia e tritanopia) nos dois temas. Se os componentes usassem hex soltos, a validação se perderia e seria impossível trocar de tema de forma consistente.

## Decisão

- Todos os valores ficam em **`apps/desktop/src/styles/tokens.css`** como CSS custom properties: `:root` para o tema claro e `:root[data-theme="dark"]` para o escuro.
- **`tailwind.config.ts`** expõe só nomes semânticos que apontam para essas variáveis (`bg-surface-1`, `text-ink-2`, `bg-btn-primary-bg`, `bg-fn-tonic`, `bg-heat-3`…).
- **Componentes nunca usam hex.** Uma regra do eslint (`no-restricted-syntax`) barra literais hex em arquivos `.svelte`.
- **Tema:** segue o sistema por padrão, com alternância manual entre sistema, claro e escuro. O valor de `data-theme` no `<html>` é sempre resolvido para `light` ou `dark` (`src/lib/theme.ts`), e um script inline no `index.html` aplica o tema antes da primeira pintura, evitando o flash. A preferência fica em `localStorage` por enquanto e vai para o banco quando houver a tela de Configurações.
- **Funções harmônicas: três cores e nunca uma quarta.** Tônica azul, subdominante verde e dominante laranja. O realce usa fundo translúcido (`--fn-highlight-opacity`: 0.18 no claro e 0.28 no escuro), e as notas continuam em `--ink`.
- **Status sempre com ícone e rótulo**, nunca só com cor.

## Consequências

- **Nenhum hex pode ser trocado sem revalidar** contraste (≥ 4.5:1 para texto) e daltonismo nos dois temas. Uma mudança de token precisa trazer essa validação no PR.
- Um tema novo, como alto contraste, vira só mais um bloco `[data-theme=…]`.
- A barra do player usa tokens próprios (`--player-*`) porque é escura nos dois temas.
