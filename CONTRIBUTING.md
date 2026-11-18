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

As lições ficam em `content/theory/`, uma por arquivo, com o nome `NN-identificador.md`. O número dá a ordem do arquivo. O identificador é o que outras lições usam em `pre_requisitos`.

### Frontmatter

```markdown
---
titulo: Intervalos
resumo: A distância entre duas notas, como nomeá-la e como reconhecê-la de ouvido.
nivel: iniciante          # iniciante | intermediario | avancado
ordem: 3                  # posição na lista
duracao: 12               # minutos de leitura
tags: [harmonia, ouvido]
pre_requisitos: [notas-e-pauta]
---
```

### Texto

O texto é Markdown comum: títulos `##`, listas, **negrito**, tabelas e citações `>`. HTML no meio do texto aparece como texto, sem ser interpretado. Escreva em PT-BR, com frases curtas, e explique cada termo na primeira vez que ele aparecer.

### Componentes interativos

Um componente é um bloco de código cuja linguagem é o nome do componente. As opções vão na mesma linha, e o conteúdo, quando houver, vai no corpo do bloco. Todos aceitam `legenda="…"`. Notas seguem a notação científica (`C4` é o Dó central, `F#3`, `Bb4`). Tonalidades vão em letra (`C`, `G`, `Bb`, `F#`).

| Componente | Opções | Corpo |
|---|---|---|
| `teclado` | `notas="C4 E4 G4"`, `de=C4`, `ate=B5`, `funcao=tonica\|subdominante\|dominante`, `rotulos=sim`, `instrumento=0` | vazio |
| `pauta` | `instrumento=0` | uma melodia em [ABC](https://abcnotation.com/) (`X:`, `M:`, `L:`, `Q:`, `K:` e as notas), desenhada pelo Verovio |
| `intervalos` | `raiz=C4`, `modo=ouvir\|adivinhar\|ambos`, `lista="3m 3M 5J"`, `instrumento=0` | vazio |
| `circulo-de-quintas` | `tom=C` | vazio |
| `campo-harmonico` | `tom=C`, `tetrades=sim`, `instrumento=0` | vazio |
| `progressao` | `tom=G`, `graus="I vi IV V7"`, `bpm=90`, `tempos=2`, `instrumento=0` | vazio |
| `linha-do-tempo` | nenhuma | um período por linha: `1600–1750 \| Barroco \| Bach, Vivaldi \| descrição` |

Exemplo:

````markdown
```teclado notas="C4 E4 G4" funcao=tonica legenda="Dó maior: Dó, Mi e Sol"
```

```pauta legenda="A escala de Dó"
X:1
M:4/4
L:1/4
Q:1/4=88
K:C
C D E F | G A B c |]
```
````

`instrumento` é o número do programa General MIDI, começando em 0 (0 = piano, 24 = violão de náilon, 73 = flauta). Os exemplos tocam num canal próprio da engine. A partitura aberta no player só é pausada.

### Cores de função

Use as funções harmônicas como no resto do app: tônica (I, iii, vi), subdominante (ii, IV) e dominante (V, vii°). São três cores e nunca uma quarta. O nome do acorde e o grau aparecem sempre ao lado da cor.

### Direitos autorais

Só use melodias em **domínio público** (folclore, compositores mortos há mais de 70 anos) ou escritas por você. Nunca transcreva música protegida, nem trechos de letras.

### Conferindo

`pnpm test` valida cada lição: metadados, pré-requisitos que existem e vêm antes, opções de cada componente, notas e graus válidos. Ele também confere se cada `pauta` é desenhada pelo Verovio, gera MIDI e tem todos os compassos completos.
