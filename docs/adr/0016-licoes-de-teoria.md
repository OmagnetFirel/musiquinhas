# 0016 — Lições de teoria: formato, componentes e áudio de prévia

- **Status:** aceito
- **Data:** 2026-11-18

## Contexto

A Fase 6 traz uma biblioteca de teoria e história. São lições em Markdown com frontmatter, abertas a contribuições da comunidade, com componentes interativos que tocam pela engine do app:

- teclado;
- círculo de quintas colorido;
- exemplo em partitura;
- intervalos audíveis.

As lições usam as três cores de função harmônica.

## Decisão

### Formato (`content/theory/NN-id.md`)

- **Frontmatter** com `titulo`, `resumo`, `nivel`, `ordem`, `duracao`, `tags` e `pre_requisitos`. Ele é lido por um parser próprio de poucas linhas, que aceita só `chave: valor` e listas `[a, b]`. Assim o app não precisa de uma biblioteca de YAML.
- **Corpo** em Markdown, processado com `marked` (MIT, cerca de 40 KB). O HTML cru é **escapado**: como as lições vêm da comunidade, nada de HTML é interpretado.
- **Componentes** são blocos de código cuja linguagem é o nome do componente: `teclado`, `pauta`, `intervalos`, `circulo-de-quintas`, `campo-harmonico`, `progressao` e `linha-do-tempo`. As opções vão na mesma linha (`chave=valor`) e o conteúdo vai no corpo do bloco.
  - Num editor comum, o arquivo continua legível.
  - Um bloco de código normal (por exemplo, `js`) continua sendo código.
- As lições entram no bundle no build (`import.meta.glob`). Não há rede nem leitura de disco em tempo de execução.
- A tela Teoria é carregada sob demanda: as lições, o `marked` e os componentes ficam num arquivo próprio de cerca de 108 KB (37 KB com gzip), fora da abertura do app.

### Partitura nas lições

O componente `pauta` recebe **ABC**, uma notação de texto curta e fácil de escrever à mão. O Verovio, já usado no app, desenha o ABC. O worker ganhou um modo `snippet`: a página fica do tamanho da música, sem título nem margens largas.

Ao tocar, as notas acendem em `--brand`, seguindo o timemap, como no player.

### Áudio de prévia (`crates/audio/src/preview.rs`)

Os exemplos não podem trocar a partitura que está carregada no player. Por isso, a engine ganhou uma **prévia**:

- uma lista de notas em milissegundos, tocada no **canal MIDI 16**, que fica reservado para isso;
- comandos `Preview` e `StopPreview`;
- começar uma prévia pausa a música, e dar play na música para a prévia;
- a prévia é montada fora da thread de áudio, e a anterior volta pela fila de descarte, como as outras estruturas. A thread de áudio não aloca nem libera memória.

Os comandos Tauri são três:

- `lesson_play`, para notas geradas no frontend (tecla, intervalo, acordes);
- `lesson_play_midi`, para o MIDI que o Verovio gera do ABC, convertido em notas pelo próprio parser SMF da engine;
- `lesson_stop`.

### Teoria no código (`apps/desktop/src/lib/theory/music.ts`)

São funções puras e testadas:

- grafia correta dos intervalos (Dó + 3m = Mi♭, não Ré♯);
- escalas maiores com uma letra por nota;
- campo harmônico em tríades e tétrades, com cifra, grau e função;
- progressões escritas em graus (`I vi IV V7`);
- o círculo de quintas.

Os graus seguem a tabela de funções do projeto: tônica I, iii e vi; subdominante ii e IV; dominante V e vii°. No círculo de quintas, o vii° aparece como diminuto (B°) na posição do relativo menor, e não como "Bm".

### Visual

- Os acordes usam o mesmo chip das cifras: fundo translúcido na cor da função, contorno e o grau escrito ao lado (`G7 · V`).
- Fora das funções, só aparecem tokens: teclas em `--surface-0` e `--ink`, marcações em `--brand`, e a linha do tempo num único tom violeta em intensidades crescentes.
- Os feedbacks do quiz de intervalos sempre têm ícone e texto (✓ / ✕), nunca só cor.

## Consequências

- **As seis lições iniciais:** notas e pauta, figuras rítmicas, intervalos, escalas maiores, campo harmônico maior e uma linha do tempo da música. Só usam melodias em domínio público ou escritas para o projeto.
- **Testes:**
  - `theory.test.ts` cobre a teoria, o parser e um "lint" de cada lição: metadados, pré-requisitos que existem e vêm antes, opções válidas, notas e graus legíveis, e o uso das três funções na lição de campo harmônico;
  - `lessons.bench.test.ts` desenha cada `pauta` no Verovio, confere a geração de MIDI e verifica se cada compasso soma a fórmula de compasso;
  - o player da engine tem um teste para a prévia: canal próprio, música pausada, substituição e parada pelo play.
- **Conferido no navegador** (lista, lições, círculo, campo harmônico, quiz e linha do tempo) nos dois temas. Nessa conferência, o quiz de intervalos tinha um bug: o `$state` do Svelte embrulhava o intervalo sorteado num proxy, a comparação por referência falhava e toda resposta saía errada. A comparação passou a ser pelo nome.
- **Sem backend**, num navegador comum, os exemplos ficam mudos, mas a interface funciona. O som só pode ser conferido no app nativo.
- Contribuir com lições está documentado em `CONTRIBUTING.md`.
