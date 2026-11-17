# Como contribuir

Obrigado pelo interesse! Este projeto aceita código, lições de teoria, traduções e relatos de partituras que o app não leu bem.

## Ambiente

Siga o [README](README.md#rodando-localmente). Antes de abrir um PR, rode:

```bash
pnpm verify
```

Esse comando roda o prettier, o eslint, o svelte-check, o vitest, o rustfmt, o clippy (`-D warnings`) e o `cargo test`.

## Regras do código

- **Código e comentários em inglês.** A interface e a documentação para o usuário ficam em PT-BR, com os textos em `apps/desktop/src/lib/i18n/`.
- **O domínio não faz I/O.** `crates/core` não acessa disco, rede nem relógio: o horário é injetado. Dados são acessados por traits de repositório (`crates/storage`).
- **Toda entidade** tem `id` (UUID v7), `created_at`, `updated_at` e `deleted_at` (soft delete).
- **Migrations só avançam.** Nunca edite uma migration já publicada. Crie uma nova.
- **Cores só por token.** Componentes nunca usam hex direto: use as classes semânticas do Tailwind (`bg-surface-1`, `text-ink-2`, `bg-fn-tonic`…). O eslint barra hex em `.svelte`. Para mudar um token, é preciso revalidar contraste e daltonismo (veja o [ADR 0006](docs/adr/0006-design-tokens.md)).
- **Um botão primário por tela.**
- **Nada de rede** no caminho principal.
- Dependência nova com mais de 5 MB, ou com licença fora de MIT/Apache/BSD/LGPL/GPL/AGPL, precisa ser discutida antes num issue. Toda dependência empacotada entra no `THIRD_PARTY_LICENSES.md`.

## Corpus de teste

Os PDFs de teste têm direitos autorais e **nunca** vão para o git. Coloque-os localmente em `fixtures/scores/` (veja o [README da pasta](fixtures/scores/README.md)). Os testes que dependem deles são pulados quando os arquivos não existem.

## Decisões de arquitetura

Mudou algo estrutural? Registre um ADR curto em `docs/adr/NNNN-titulo.md` usando o [modelo](docs/adr/0000-template.md).

## Lições de teoria

As lições ficam em `content/theory/` como Markdown com frontmatter (`nivel`, `tags`, `pre_requisitos`). O formato e os componentes interativos disponíveis serão documentados aqui na Fase 6.
