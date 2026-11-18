# 0014 — Praticar: detecção de notas, score following e controle de andamento

- **Status:** aceito
- **Data:** 2026-11-17

## Contexto

No modo Praticar, o músico toca uma parte (por exemplo, a melodia de Bella Ciao) e o app toca o resto: as outras partes e o acompanhamento das cifras. O app segue o andamento do músico e marca acerto ou erro em cada nota. Tudo roda localmente: o áudio do microfone é analisado em memória e nunca gravado.

## Decisão

### Captura

- O microfone é capturado com `cpal`, na entrada padrão, numa thread própria (`crates/audio/src/input.rs`). O sinal vira mono e passa para a análise por um ring buffer sem lock (`rtrb`, cerca de 2 s).
- A latência de captura é medida pelos timestamps do host. Nesta máquina: 10,8 ms.
- No macOS, o pedido de permissão do microfone vem do `Info.plist` (`NSMicrophoneUsageDescription`).

### Detecção de notas (`crates/practice/src/detect.rs`)

- **Altura:** método de McLeod (crate `pitch-detection`, MIT/Apache) em janelas de 2048 amostras, a cada 256 amostras (cerca de 5 ms).
- **Ataques:**
  - **subida de energia:** o nível sobe 6 dB ou mais acima do mínimo registrado *desde o último ataque*. Assim, uma nota repetida só conta se o som realmente cair entre as duas, e a subida contínua do próprio ataque não dispara duas vezes;
  - **mudança de altura em legato:** uma altura nova fica estável por 3 janelas enquanto o som continua.
- O ataque é reportado quando a altura estabiliza, entre 15 e 25 ms depois, mas com o carimbo de tempo do próprio ataque.
- **Precisão** (testes com áudio sintético e ruído): altura em ±0,3 semitom e tempo em ±25 ms. Silêncio e ruído não geram notas.

### Seguimento da partitura (`crates/practice/src/follow.rs`)

- **Notas esperadas:** as notas da parte escolhida, com tick e altura. Elas vêm do MEI do Verovio (pauta → parte, altura com `accid.ges`) e do timemap (repetições expandidas). Os ids `-rendN` das repetições são normalizados para o elemento gravado. Acordes viram só a nota mais aguda, porque o detector é monofônico. Notas ligadas por ligadura não contam de novo.
- **Casamento:** o músico toca em ordem, então cada nota detectada é comparada com as próximas notas esperadas (até 4). Vale a primeira com a altura certa, aceitando erro de oitava. As notas puladas viram **perdidas**. O tempo é medido em relação ao acompanhamento.
- **Veredito:** **certa** (dentro de ±¼ de tempo), **adiantada** ou **atrasada**, **errada** (altura diferente) ou **não tocada**. Na partitura, cada nota recebe a cor de status e um símbolo (✓ ~ ✕ –). A cor nunca é a única pista.
- **Andamento do músico:** regressão linear (tempo real × tick esperado) sobre os últimos 8 acertos de altura.
- **Controle (`Conductor`):**
  - **Seguir meu andamento:** a velocidade alvo é o andamento do músico, com correção de fase de 15% por tempo de defasagem, suavizada para não oscilar, entre 40% e 160%;
  - **Esperar por mim:** se o acompanhamento passa meio tempo de uma nota que ninguém tocou, ele pausa naquela nota e volta quando ela soar.

### Sessões

- Ao parar, o app grava uma `PracticeSession` com início e fim, BPM médio, a parte com o instrumento e a precisão (`PracticeRepository`, tabela da migration v1).
- Práticas com menos de 10 s não são registradas. Elas servem de base para as métricas da Fase 5.

### Interface

- O modo Praticar usa a mesma tela da partitura, com um painel acima dela. O painel tem:
  - a escolha da parte e as opções "Seguir meu andamento", "Esperar por mim" e "Contagem";
  - o nível do microfone, a nota ouvida e o andamento atual;
  - a contagem de certas, fora do tempo, erradas e não tocadas, e o resumo ao final.
- As cores de função harmônica não aparecem nesse modo.

## Consequências

- **Aceite simulado** (`crates/practice/tests/bella_ciao.rs`): Bella Ciao (80 notas, com ritornelo), sintetizada a 85% do andamento, com ±15 ms de variação e uma nota meio tom acima, passa pelo detector, pelo seguidor e pelo controle. Resultado:
  - 77 certas, 2 atrasadas (antes de o andamento estabilizar) e 1 errada, que é exatamente a nota alterada, sem nenhuma perdida;
  - o acompanhamento converge para 0,850×.
- Instrumentos polifônicos (piano tocando acordes) têm só a nota mais aguda avaliada. Avaliar polifonia fica para depois.
- Com microfone e alto-falante juntos, o som do próprio app pode vazar para o microfone. A parte do músico fica muda, mas o acompanhamento ainda pode confundir o detector. Fones de ouvido são recomendados, e a interface ainda precisa avisar isso.
