# 0020 — Praticar sem a música e sem atraso ao esperar

- **Status:** aceito
- **Data:** 2026-11-19

## Contexto

Com teclado MIDI, o som já sai do instrumento: o músico quer que o app só marque as notas certas e erradas. No modo "Esperar por mim", a sequência de notas parecia atrasada por dois motivos:

- **Contagem a cada retomada:** cada vez que o app retomava depois de esperar uma nota, o motor refazia a contagem de um compasso. As notas tocadas durante essa contagem eram ignoradas.
- **Músico mais rápido que a música:** notas tocadas mais de 1,5 tempo à frente da música eram descartadas como ruído, e as que contavam eram marcadas como adiantadas.

## Decisão

- **Novo botão "Tocar a música junto":**
  - Desligado, todas as trilhas ficam mudas e restam só o cursor e a contagem.
  - Sem escolha salva, começa desligado com instrumento MIDI e ligado com o microfone.
  - A escolha fica salva neste computador.
- **`Command::Resume`:** toca a partir da posição atual sem contagem. O Praticar usa esse comando ao retomar depois de esperar.
- **"Esperar por mim":**
  - quando o músico acerta uma nota à frente da música, a música pula até ela;
  - nota adiantada conta como certa (`Follower::early_is_hit`).
- **Entrada MIDI:** o filtro de "som perdido longe da próxima nota" não vale. Toda tecla é intencional.
- **Fim da prática:** os mutes do mixer são reaplicados (`player.applyMutes`), para não perder partes que o músico já tinha silenciado.

## Adendo — só avança com a nota certa e "Recomeçar"

- **"Esperar por mim" só avança com a nota certa (`Follower::strict`):**
  - só a próxima nota ou o próximo acorde pode ser tocado;
  - uma nota errada fica vermelha e conta como erro, mas a nota a tocar continua a mesma. Cada tentativa errada entra em `Stats::wrong` e em `judged`;
  - não dá para pular notas.
- **Botão "Recomeçar":**
  - durante a prática, volta ao ponto onde ela começou, com contagem, e apaga as marcações (`practice_restart` e o evento `practice://restart`);
  - fora da prática, apaga as marcações e volta ao início da partitura.

## Adendo — tempo de resposta

Na prática, cada milissegundo entre a tecla e a marca na tela conta:

- **A tecla acorda o laço:** com MIDI, o laço do Praticar espera no canal do instrumento (`MidiIn::wait`) em vez de dormir 8 ms entre leituras.
- **A música para na nota:** no "Esperar por mim", a música para exatamente na nota esperada, não meio tempo depois. O cursor não passa da nota e não volta.
- **Retomada certa:** a música só retoma quando a nota (ou todas as notas do acorde) está certa. Uma nota errada não faz a música andar e parar de novo.
- **Marcações incrementais:** antes, cada nota avaliada apagava e refazia todas as marcas, medindo cada nota de novo (um reflow por nota, cada vez mais lento com o avanço da música). Agora:
  - só a nota que mudou é tocada no DOM;
  - as posições são medidas uma vez por gravura;
  - todas as leituras vêm antes das escritas.
