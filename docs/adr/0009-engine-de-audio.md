# 0009 — Engine de áudio: sequenciador próprio, sem alocação nem locks

- **Status:** aceito
- **Data:** 2026-11-17

## Contexto

O player precisa de latência de saída abaixo de 30 ms, andamento de 25% a 200% sem mudar a altura, transposição, loop A–B, metrônomo com contagem, mute/solo e troca de instrumento sem cortar o som. Um callback de áudio que aloca memória ou espera um lock causa estalos.

## Decisão

- **Fonte dos eventos:** o MIDI gerado pelo Verovio (`renderToMIDI`) a partir do MusicXML. O crate traz um **leitor SMF próprio e mínimo** (`crates/audio/src/midi.rs`), para não depender de outra crate com licença fora da lista do projeto.
- **`Song`** (montada fora da thread de áudio): uma lista única de eventos ordenada, mapa de andamento, mapa de compassos e cliques do metrônomo pré-calculados. Em compassos compostos (6/8, 12/8), o clique cai na semínima pontuada.
- **`Player`** (roda dentro do callback):
  - processa em blocos de 64 amostras, o que dá cerca de 1,3 ms de granularidade;
  - **andamento:** avança `ticks/amostra = bpm × velocidade × ppq / 60 / taxa`. Como ressintetiza o MIDI, a altura nunca muda;
  - **transposição:** aplicada no NoteOn. Uma tabela canal × tecla guarda a nota que está soando, para que o NoteOff sempre case, mesmo que a transposição mude no meio da nota. O canal de percussão (10) não é transposto;
  - **troca de instrumento:** só envia um Program Change para o canal da faixa. As vozes que já soam continuam e as notas seguintes usam o timbre novo. A troca também vence os Program Changes que vêm do próprio arquivo;
  - **loop A–B, contagem de um compasso e metrônomo:** acontecem na própria linha do tempo do player.
- **Comunicação:** ring buffers SPSC sem lock (`rtrb`).
  - Comandos entram por um ring.
  - Músicas e synths antigos voltam por outro ring de "lixo" e são liberados fora da thread de áudio.
  - A posição é publicada em atômicos e lida por uma thread que emite `player://position` para a interface a cerca de 60 Hz. Entre um evento e outro, a interface interpola a posição a cada quadro.
- **Saída:** `cpal` com buffer fixo de 256 amostras quando o host aceita. Se não aceitar, usa o padrão do sistema. A latência é medida pelos timestamps do host (`playback − callback`) e aparece em Configurações.
- O stream é aberto **fora da thread principal**, porque o WASAPI leva cerca de 0,6 s para inicializar e isso atrasaria a abertura da janela.

## Consequências

- **Medido nesta máquina** (Realtek, WASAPI, 48 kHz): **10 ms** de latência de saída. O synth renderiza 3 s de áudio em cerca de 50 ms, ou seja, cerca de 60 vezes mais rápido que o tempo real.
- O `Player` é genérico sobre `SynthSink`, então os testes usam um synth falso e verificam a ordem exata das mensagens sem precisar de placa de som.
- As dependências são compiladas com `opt-level = 2` mesmo no perfil de desenvolvimento, para o synth não engasgar no `pnpm tauri dev`. Em troca, a primeira compilação demora mais.
- Para a Fase 4 (seguir o andamento do usuário), basta trocar o `speed` em tempo real por um valor que vem do score following.
