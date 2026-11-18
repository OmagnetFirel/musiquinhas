# 0015 — Métricas: o que é medido, como é agregado e como é desenhado

- **Status:** aceito
- **Data:** 2026-11-18

## Contexto

A Fase 5 mostra a evolução do músico a partir das sessões gravadas pelo modo Praticar. Os dados são:

- um mapa de calor do ano, no estilo do GitHub;
- o tempo de prática por semana e por música;
- a curva de andamento de cada peça;
- a precisão por trecho, quando houver microfone;
- os marcos de progresso.

A motivação vem dos **marcos**, não de sequências de dias seguidos. Dias sem prática não são punidos.

## Decisão

### Dados gravados (migration v4)

A sessão de prática ganhou quatro campos:

- `target_bpm`: o andamento escrito da partitura no momento da prática. Ele permite o marco "chegou ao andamento original" mesmo se a partitura mudar depois.
- `completed`: a prática começou na primeira nota e terminou no fim da música, sem nenhuma pausa de "Esperar por mim" e com no máximo 10% de notas não tocadas.
- `measures`: notas avaliadas e notas com a altura certa, por compasso. O número é o `@n` do MEI, ou a posição do compasso quando `@n` não é numérico. As repetições somam no mesmo compasso.
- `simulated`: marca as sessões geradas pelo seed de desenvolvimento, que podem ser apagadas de uma vez.

### Agregação (`crates/practice/src/metrics.rs`)

As métricas são funções puras das sessões. O frontend passa o fuso local em minutos, para que os dias sejam os dias do músico. A troca de horário de verão não é tratada, e pode deslocar sessões feitas perto da meia-noite.

- **Mapa de calor:** 53 semanas a partir da segunda-feira. Os níveis vêm de limites fixos em minutos, já existentes desde a Fase 0: até 15 min, até 30 min, até 1 h e 1 h ou mais. Limites fixos dão a cada cor um significado estável, ao contrário dos quartis do GitHub, que mudam com o histórico.
- **Tempo por semana:** as últimas 26 semanas, com as semanas vazias mostradas como zero, sem destaque nem alerta. **Tempo por música:** o total de cada peça.
- **Curva de andamento:** o andamento mais rápido de cada dia, que mostra o progresso ("de 60 para 92 BPM"), e não a média com o aquecimento lento. A precisão do dia aparece no tooltip e na tabela.
- **Precisão por trecho:** soma as últimas 5 práticas com microfone, em grupos de 4 compassos. Os grupos abaixo de 85% aparecem como "Trechos para reforçar", do pior para o melhor.
- **Marcos:** são derivados das sessões e não gravados, então não ficam inconsistentes se uma sessão for apagada. Cada marco conta só na primeira vez, por música:
  - primeira prática;
  - chegou ao andamento original (98% do escrito, para tolerar arredondamento);
  - tocou do início ao fim sem parar;
  - 90% das notas certas.

  A tabela `milestones` da v1 fica reservada para marcos manuais no futuro.

### Gráficos (ECharts 6, Apache-2.0)

- Só os módulos usados são importados: barras, linha, heatmap, calendário, grade, tooltip, `visualMap` e `markLine`, com o renderizador SVG.
- A tela Métricas é carregada sob demanda. O ECharts fica num chunk próprio de cerca de 620 KB (209 KB com gzip) e não pesa na abertura do app. O pacote npm tem 60 MB descompactado, mas quase tudo são outros formatos de distribuição que não entram no build.
- As cores vêm dos tokens, lidos em tempo de execução com `getComputedStyle`. Os gráficos se redesenham quando `data-theme` muda. Um teste garante que toda cor usada nas opções é um token.
- As regras de `docs/adr/0006` são seguidas:
  - uma série por gráfico, em `--brand`;
  - linhas de 2 px;
  - grade e eixos em `--border` e `--ink-muted`;
  - o mapa de calor usa `--heat-0` a `--heat-4` e tem legenda "Menos → Mais".
- Todo gráfico tem tooltip e o botão "Ver como tabela", que troca o gráfico por uma tabela com os mesmos dados.
- O texto de acessibilidade automático do ECharts fica desligado, porque só existe em inglês. O gráfico tem um rótulo em PT-BR, e a tabela traz a informação.

### Seed de desenvolvimento (`crates/practice/src/seed.rs`)

É um histórico determinístico de 8 meses sobre as primeiras músicas da biblioteca:

- mais prática nos fins de semana;
- uma pausa de duas semanas;
- andamento subindo de 60% para o escrito ao longo de cerca de 140 dias;
- dois trechos difíceis por música.

Na interface, ele só aparece em builds de desenvolvimento, nos botões "Gerar" e "Remover sessões simuladas". O exemplo `cargo run -p musiquinhas-practice --example metrics_json` imprime as métricas do seed em JSON, para conferir a tela num navegador sem o backend.

## Consequências

- **Aceite:**
  - O teste `seed::tests::seeded_history_feeds_every_metric` garante que:
    - os 4 níveis aparecem;
    - a pausa não gera dia nenhum;
    - cada música começa abaixo de 70% do andamento e chega ao escrito;
    - os trechos difíceis do seed estão entre os dois piores;
    - os quatro marcos aparecem.
  - Na tela, com o seed, os cinco gráficos foram conferidos nos temas claro e escuro, incluindo a troca de tema ao vivo, os tooltips e as tabelas. As cores do mapa de calor batem exatamente com os tokens de cada tema.
- As sessões gravadas antes da v4 não têm andamento escrito nem dados por compasso. Elas entram no mapa de calor, nos tempos e na curva, mas não nos marcos de andamento nem na precisão por trecho.
