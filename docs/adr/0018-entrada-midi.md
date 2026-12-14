# 0018 — Praticar com instrumento MIDI (USB e Bluetooth)

- **Status:** aceito
- **Data:** 2026-11-18

## Contexto

Até aqui o modo Praticar só ouvia o microfone (ADR 0014). Isso traz três limitações:

- a detecção é monofônica: de um acorde, só a nota mais aguda é avaliada;
- a altura e o ataque são estimados, com erro de oitava e cerca de 20 ms de atraso;
- o acompanhamento pode vazar do alto-falante para o microfone.

Teclados digitais e muitos outros instrumentos enviam as notas por MIDI, pelo cabo USB ou por Bluetooth LE (BLE-MIDI). Com MIDI, a nota chega exata no momento em que a tecla é tocada.

## Decisão

### Captura (`crates/audio/src/midi_input.rs`)

- Usa a crate `midir` (MIT), que fala com a pilha MIDI do próprio sistema:
  - CoreMIDI no macOS;
  - ALSA no Linux;
  - no Windows, a API WinRT `Windows.Devices.Midi` (feature `winrt`). A API antiga (WinMM) não enxerga instrumentos Bluetooth; a WinRT lista os instrumentos USB e os BLE-MIDI pareados no Windows 10/11.
- O app não faz pareamento Bluetooth. O usuário pareia o instrumento nas configurações do sistema; no macOS, pelo app "Configuração de Áudio e MIDI". Depois disso, o instrumento aparece na lista como qualquer outra entrada MIDI.
- Só os note-on contam, de qualquer canal; um note-on com velocidade 0 é um note-off. Cada mensagem recebe a hora de chegada (`Instant`) no callback e vai para a thread da prática por um canal.
- Não há rede: tudo passa pelo sistema local.

### Seguimento

- A thread da prática lê de uma fonte única (`Source`): o microfone, com o detector, ou o MIDI. O restante do caminho não muda: seguidor, controle de andamento e sessão.
- Com MIDI, o seguidor roda em modo **polifônico** (`Follower::polyphonic`):
  - todas as notas de um acorde ficam na lista, e cada uma é avaliada;
  - a altura precisa ser exata, sem a tolerância de oitava do microfone;
  - o lookahead conta **ataques** (uma nota ou um acorde inteiro), não notas;
  - uma nota tocada só marca como perdidas as notas de ataques anteriores; as outras notas do mesmo acorde continuam esperando;
  - o andamento usa uma âncora por ataque, não por nota do acorde.
- O modo monofônico (microfone) não muda.

### Interface

O painel do Praticar ganhou:

- **Entrada:** Microfone ou um instrumento MIDI conectado, com um botão para procurar de novo depois de conectar ou parear. A escolha fica salva no navegador do app; se o instrumento sumir, a entrada volta para o microfone.
- **Som da parte:** o instrumento da parte escolhida, o mesmo seletor do painel Partes do Player.
- Com MIDI, o medidor de nível do microfone dá lugar ao nome do instrumento.

## Consequências

- Testes: parser de mensagens MIDI e seguidor polifônico (acorde fora de ordem, oitava errada, ataque pulado).
- Sem instrumento MIDI nesta máquina, o caminho completo com um teclado real (USB e Bluetooth) ainda não foi testado.
- `midir` com WinRT acrescenta pouco ao executável, porque o crate `windows` já está na árvore pelo Tauri.
- O instrumento toca o próprio som. Com o som ligado no teclado, o app só toca o acompanhamento, porque a parte do músico já fica muda durante a prática.
