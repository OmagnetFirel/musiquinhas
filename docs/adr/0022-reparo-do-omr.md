# 0022 — Reparos automáticos do OMR e correções na revisão

- **Status:** aceito
- **Data:** 2026-11-19

## Contexto

Um lead sheet em 12/8 (fonte jazz) saiu do Audiveris com três problemas:

- **Sem fórmula de compasso:** a reprodução, o metrônomo e a contagem trataram a música como 4/4.
- **Um "8" na clave:** o "8" do 12/8 virou marca de oitava abaixo, e todas as notas foram escritas uma oitava abaixo para combinar.
- **Ritmos errados:** pontos de aumento perdidos deixaram compassos com 6,5 a 7,5 tempos.

Além disso:

- O título saiu de um subtítulo pequeno ("Lead Sheet m Em").
- Cifras e letras vieram como texto solto, porque o Audiveris tem a leitura de cifras desligada por padrão.

## Decisão

- **Opções do Audiveris** (`-constant`):
  - leitura de cifras e de letra ligadas (`ProcessingSwitches.chordNames` e `lyrics`);
  - o OCR continua só em inglês. Com `eng+por`, o swan-lake perdeu a marca de andamento (♩ = 80); com só inglês, ela volta.
- **Reparo do MusicXML** (`musiquinhas_import::repair::repair_omr`). Roda só quando o OMR não achou nenhuma fórmula de compasso:
  - **Fórmula de compasso:** é deduzida da mediana da duração dos compassos.
    - É composta (6/8, 9/8, 12/8) quando as colcheias vêm agrupadas de três em três ou quando havia o "8" fantasma na clave.
    - Caso contrário, é simples (2/4, 3/4, 4/4).
  - **"8" na clave de sol:** a marca de oitava abaixo é removida, e as alturas da parte sobem uma oitava, para as notas continuarem nas mesmas linhas.
- **Título:** em PDFs, o título vem do nome do arquivo ("the-world-we-knew" → "The world we knew"). Pode ser renomeado na revisão, como antes.
- **Revisão:**
  - seletor de compasso;
  - botão "Tirar o 8" quando a clave tem marca de oitava;
  - lista dos compassos que não fecham na fórmula, com clique para pular até o compasso. Compasso inicial ou final curto é anacruse e não entra na lista.
- **Corpus:** o relatório de acurácia (`pnpm test:corpus`) aplica os mesmos reparos que o app.

## Consequências

- Os ritmos errados não são adivinhados: a revisão aponta onde estão.
- Partituras já importadas não mudam sozinhas. Dá para corrigir na revisão (compasso e "Tirar o 8") ou apagar e importar de novo.
- O importador vetorial (ADR 0012) continua sendo o caminho para PDFs do MuseScore.
