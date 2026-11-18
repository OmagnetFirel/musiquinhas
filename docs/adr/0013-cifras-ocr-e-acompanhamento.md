# 0013 — Cifras: OCR com o Tesseract do pacote do Audiveris, parser de acordes e acompanhamento

- **Status:** aceito
- **Data:** 2026-11-17

## Contexto

As cifras do corpus ("Como é grande meu amor" e "Asa Branca") são **imagens** impressas em PDF. Elas têm acordes em negrito sobre a letra em fonte monoespaçada e, numa delas, duas colunas. Não há ritmo nem melodia: o usuário define andamento, compasso e duração de cada acorde, e o app toca um padrão de acompanhamento. O prompt pede o Tesseract como sidecar ou módulo opcional.

## Decisão

### OCR: o Tesseract que já vem no pacote do Audiveris

- O pacote oficial do Audiveris 5.11 traz o **Tesseract 5.5.2 completo**: executável e bibliotecas nativas dentro dos jars do JavaCPP (`tesseract-*-<plataforma>.jar` e `leptonica-*-<plataforma>.jar`). O instalador do módulo **extrai esses binários** para `modules/audiveris-5.11.0/tesseract/` e baixa o `por.traineddata`, com SHA-256 fixo, do mesmo commit do `tessdata` que o `eng`.
- Isso dispensa um segundo instalador por sistema (o Tesseract não tem binários portáteis oficiais para Windows) e evita dobrar o download. Quem já tinha o módulo instalado só baixa os 15 MB que faltam ("Atualizar módulo").
- Alternativa descartada: o `ocrs` (Rust puro). O alfabeto dele é só ASCII, sem acentos e sem "°", o que é inaceitável para letra em português e para acordes diminutos.
- **Chamada:** a página é rasterizada a 300 dpi pelo PDFium e o Tesseract roda com `-l por+eng --psm 3` e saída TSV, que traz uma caixa por palavra, linha e bloco. O modo 3 separa as colunas.
- **Correção de acordes:** um token que **não** é reconhecido como acorde (por exemplo, um "C" em negrito lido como "[" ou "(o") é recortado, ampliado e relido em modo de palavra única (`--psm 8`, ou `10` para um caractere), só com caracteres de acorde. Um token que já foi reconhecido nunca é relido, porque a releitura restrita poderia perder o "°".

### Montagem da cifra (`crates/import/src/chart.rs`)

- **Classificação das linhas:**
  - **acordes:** 70% ou mais dos tokens são acordes válidos, e a linha é esparsa (pouca tinta em relação à largura);
  - **seção:** `[1a parte]` (com correção do OCR "la" → "1ª") e `//`;
  - **letra:** todo o resto.
- **Colunas:** cada linha é atribuída à metade esquerda ou direita da página. A leitura segue a coluna da esquerda e depois a da direita.
- **Alinhamento:** cada acorde é ancorado na **sílaba** da palavra logo abaixo, usando a largura média dos caracteres daquela palavra. Assim o alinhamento não depende dos espaços que o OCR inventa.
- **Título e artista:** são as linhas legíveis acima da música. Logotipos, com baixa confiança ou todo em maiúsculas, são descartados.

### Acordes e funções harmônicas (`crates/core`)

- O parser normaliza `Eb°`/`Ebº`, `F#m7`, `B7(9)`, `B7(♭9)`, `EΔ7(♯11)`, `E7M`, `Am7(b5)`, `Bø`, `A13`, `G4` (sus4), `C/E` e `B7alt`, além de nomes latinos (`ré`, `sib`, `Fá#m`). A grafia de saída é a brasileira (`7M`, `°`).
- A análise funcional clássica usa **três** funções. Ela reconhece:
  - os graus diatônicos (maior e menor, com o V do menor harmônico);
  - os **dominantes secundários** (`V/x`), inclusive o diminuto de passagem (`vii°/x`);
  - os **acordes de empréstimo** (iv, ♭VI, ♭VII, ♭III).
- **Tonalidade:** é estimada pelo maior número de acordes diatônicos, com bônus para o primeiro e o último acorde.
- **Cores:** cada acorde aparece num chip com a cor da função em fundo translúcido, a borda **tracejada** no dominante secundário e **pontilhada** no empréstimo. O nome e o grau ficam sempre escritos (`E7 · V/vi`). As cores podem ser desligadas em Configurações.

### Acompanhamento (`crates/audio/src/accomp.rs`)

- **Padrões:**
  - **Bloco:** acorde e baixo na cabeça do compasso;
  - **Arpejo:** colcheias;
  - **Batida de violão:** D·DU·UDU, com as notas escalonadas como numa palhetada;
  - **Baião:** baixo pontuada + semicolcheia + semínima (tônica, quinta, tônica) e acordes nos contratempos.
- **Voicings:** até 4 vozes. Para caber, cai primeiro a quinta e depois a fundamental. A região é a média (Mi3 a Dó5), sempre na inversão mais próxima do acorde anterior.
- **Cifras:** a música é só o acompanhamento, em PPQ 480. O app calcula a mesma linha do tempo para destacar o acorde atual.
- **Lead sheets:** os `<harm>` do MEI do Verovio são posicionados pelo `tstamp` e pelo início de cada compasso no timemap, que já expande as repetições. O acompanhamento entra nos canais 10 e 11 como duas faixas novas (com mudo e solo), sem mexer na melodia.

### Persistência

- A tabela `chord_charts` (migration v3) guarda o documento em JSON, com id, datas, título e hash como colunas. A edição é salva automaticamente.

## Consequências

- **Corpus:**
  - **100% dos acordes** em "Asa Branca" (9/9) e em "Como é grande meu amor" (39/39), com título e seções corretos;
  - cerca de 2 a 3 s de OCR por página.
- A letra pode ter erros pontuais de OCR ("ndo" no lugar de "não"). Ela pode ser editada na tela da cifra.
- Os lead sheets dependem do que o OMR leu: o Bella Ciao saiu com 3 de 9 cifras. Um lead sheet em MusicXML com cifras completas gera o acompanhamento inteiro. A fixture `ode-lead-sheet.musicxml` mostra isso.
- Editar as cifras de um lead sheet na tela de Revisão ainda não é possível. Fica como trabalho futuro.
- Os binários do Tesseract no macOS e no Linux saem dos jars correspondentes, mas **não foram testados**.
