# 0024 — Harmonização automática e formas de acorde por instrumento

- **Status:** aceito
- **Data:** 2026-11-20

## Contexto

O acompanhamento (ADR 0013) só existe quando a partitura traz cifras. O pedido é que o app **crie** os acordes a partir da melodia, seguindo a teoria musical, com estilos (simples, popular, jazz), mais de uma sugestão, densidade harmônica ajustável e uma explicação de cada escolha. Também precisa **rearmonizar** as cifras que já existem. Além disso, o app deve mostrar **como formar cada acorde com as mãos no piano**, num desenho que aceite outros instrumentos (violão, ukulele…) no futuro. O algoritmo tem que ser o mais rápido possível.

## Decisão

### Um crate novo e puro: `crates/arrange`

Ele fica sem I/O e sem dependências novas, só `musiquinhas-core` e `serde`. O shell do Tauri converte o MIDI carregado em notas e chama o crate.

### Entrada: a textura da música

- **Notas:** vêm do MIDI da partitura carregada no player, com as repetições já expandidas, exceto o canal de bateria.
- **Peso de cada nota:** a nota mais aguda soando no ataque é a **melodia** (peso 1). As demais entram com peso 0,35. Assim os acordes também respeitam a mão esquerda que já está escrita na partitura.
- **Compassos:** os inícios vêm do timemap do Verovio, que acerta a anacruse. A fórmula de compasso vem do MIDI.
- **Perfil de um trecho:** é um vetor de 12 classes de altura. Cada nota soma `duração × (0,5 + peso métrico)`, e o peso métrico vale 1 na cabeça do compasso, 0,8 no meio, 0,65 nos outros tempos, 0,4 nas subdivisões e 0,25 no resto. Uma nota que só continua soando de antes vale 0,35. As notas de tempo forte também vão para um segundo vetor, que pune uma dissonância no tempo forte.

### Tonalidade

- O app usa a **correlação de Krumhansl–Kessler** contra os 24 perfis.
- Os perfis são normalizados uma vez só: média zero e norma 1. Cada compasso então custa 24 produtos escalares de 12 termos.
- A correlação é calculada numa janela de 5 compassos, somada à metade da correlação global.
- Depois, um **Viterbi sobre as 24 tonalidades** suaviza o resultado: mudar de tom custa 0,8, e isso evita modulações espúrias.
- O usuário pode **forçar o tom**.

### Harmonização: Viterbi sobre acordes candidatos

- **Trechos:** a música é dividida em trechos de 1 compasso, ½ compasso ou 1 tempo, conforme a densidade escolhida. Um compasso de 3 tempos com 2 acordes vira 2+1.
- **Vocabulário:** é montado por tonalidade e estilo.
  - **Simples:** I, IV, V, vi (no menor: i, iv, V, VI).
  - **Popular:**
    - tríades e tétrades diatônicas;
    - V7 dos graus ii a vi;
    - empréstimos iv, ♭VI e ♭VII;
    - no menor, também o IV dórico e a terça de picardia.
  - **Jazz:** a melhor harmonização popular, depois rearmonizada (veja abaixo).
- **Nota de cada acorde num trecho (emissão):**
  - cada nota do perfil soma conforme o papel que tem no acorde: fundamental e terça 1; quinta 0,75; sétima 0,7; sexta 0,45;
  - uma nota fora do acorde mas dentro da escala tira 0,4; uma cromática tira 1;
  - fora do acorde num tempo forte, tira mais 0,6;
  - o total é normalizado pelo peso do trecho e somado a um **prior** por grau (I e V7 são comuns; iii e vii°, raros).
- **Cadências:**
  - o primeiro trecho prefere a tônica;
  - o último exige a tônica (+2 contra −1);
  - fins de frase favorecem I e V (cadência autêntica e meia cadência);
  - fim de frase = nota longa ou pausa no fim do compasso, ou a cada 4 e 8 compassos.
- **Transição entre acordes (harmonia funcional):**
  - **movimento da fundamental:** quinta descendente +0,35; segunda ascendente +0,1; trítono −0,35;
  - **função:** D→S −0,35; S→D +0,15;
  - **resolução:** todo dominante (e todo diminuto de passagem) tem um **alvo**; resolver nele dá +0,55;
  - **dominante secundário sem resolução:** −0,9;
  - **ritmo harmônico:** trocar de acorde no meio do compasso custa um pouco, e manter o acorde ali dá um pequeno bônus.
- **Custo:** `O(T·N²)`, com T trechos e N ≈ 25 candidatos. As matrizes de transição são calculadas uma vez para cada par de tonalidades e as emissões ficam numa tabela plana, então nada é alocado no laço interno. Medido em release: 400 compassos com 2 acordes por compasso e 3 sugestões, incluindo tonalidade e explicações, levam cerca de 6 ms; planejar 2.000 acordes no piano leva cerca de 10 ms.
- **3 sugestões:** a 2ª e a 3ª rodam o mesmo Viterbi com uma **penalidade de diversidade** nos acordes já escolhidos pelas anteriores, exceto no primeiro e no último trecho. Assim saem harmonizações realmente diferentes para comparar ouvindo, e não variações de um único acorde, como o k-melhores daria.

### Rearmonização (`reharm`)

- Ela parte das cifras da partitura ou da harmonização popular e aplica regras clássicas de jazz, em três níveis:
  1. **cor:** I→7M (ou 6, se a melodia está na fundamental); ii→m7; V→7(9), ou 7(♭9) se a melodia pede;
  2. **ii–V:** ii–V antes de cada alvo e dominantes secundárias na metade final do acorde anterior;
  3. **+ trítono:** substituto de trítono nos dominantes que resolvem;
  4. **+ diminuto:** diminuto de passagem entre graus vizinhos.
- Toda troca só entra se a melodia continua cabendo. O critério é que o encaixe não caia mais que 0,15 em relação ao acorde original.
- Cada acorde trocado guarda o **motivo** (`substitution`).

### "Por que esse acorde?"

Cada evento leva:
- a tonalidade, o grau, a função e a relação (as mesmas cores e bordas do ADR 0013);
- as notas da melodia que o sustentam, com o papel e a participação de cada uma;
- a fração da melodia que é nota do acorde;
- o movimento a partir do acorde anterior (cadência autêntica, plagal, meia, de engano, resolução de dominante secundária ou de trítono, passagem, mudança de tom);
- a substituição, quando houver.

O texto é montado na interface (PT-BR) a partir desses códigos; o Rust só devolve dados.

### Formas de acorde: um modelo por instrumento

- **O traço `Instrument`** (em `arrange::shapes`) tem quatro partes:
  - `candidates(chord)`: as formas possíveis;
  - `cost(shape)`: a dificuldade de uma forma;
  - `movement(a, b)`: o deslocamento da mão;
  - `diagram(shape)`: o desenho serializável.
- **Planejamento da sequência:** uma função genérica, `plan`, escolhe a forma de cada acorde com **o mesmo Viterbi**. O custo total é dificuldade mais movimento, então as formas vizinhas ficam perto umas das outras (condução de vozes). Isso vale para qualquer instrumento.
- **O `Diagram`** é um enum com `kind`. Hoje existe só `keyboard`: notas MIDI, mão, dedo e papel no acorde. Um instrumento novo só precisa de mais uma variante (por exemplo `fretboard`, com corda, casa, dedo e pestana), da implementação do traço e de um componente de desenho na interface.
- **Piano:**
  - **Mão direita:** acorde em posição cerrada, em todas as inversões, com a nota mais grave entre Fá3 e Sol4. Com 5 notas ou mais, saem primeiro a quinta e depois a fundamental, que já está no baixo.
  - **Mão esquerda:** baixo da cifra, ou baixo e quinta, ou oitava (baixo entre Mi2 e Mi3; Dó4 = dó central).
  - **Dedilhado:** segue a regra pedagógica. Mão direita: 1-3-5 no estado fundamental e na 2ª inversão, 1-2-5 na 1ª inversão. Com 4 notas: 1-2-3-5, ou 1-2-4-5 se o maior intervalo está no meio. Mão esquerda: 5-1.
  - **O custo pune** abertura, polegar em tecla preta e distância do centro do teclado. O movimento é a soma das distâncias, voz a voz.

### Interface

- O player ganha o painel **Acordes**. Nele o usuário escolhe a fonte: as cifras da partitura, criar pela melodia ou rearmonizar. Também escolhe o estilo, a densidade, o tom e uma das 3 sugestões.
- Uma faixa de acordes segue a reprodução e permite clicar para pular até um acorde. O acorde em foco mostra o "por quê" e o desenho do teclado, com as duas mãos em cores diferentes e o número do dedo.
- O acompanhamento (ADR 0013) toca a harmonização escolhida.

## Consequências

- Qualquer partitura ganha acompanhamento, não só os lead sheets.
- A harmonização não é única. O resultado é uma boa proposta tonal, e a música modal ou muito cromática fica mais genérica.
- As repetições são harmonizadas como foram tocadas no MIDI, então uma repetição pode receber acordes diferentes. Ainda não dá para gravar os acordes gerados de volta na partitura (como `<harmony>`).
- Para adicionar violão, é preciso implementar `Instrument` com afinação e casas, criar `Diagram::Fretboard` e um componente de desenho. O planejamento da sequência já está pronto.
