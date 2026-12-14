# 0021 — Mascote Ária

- **Status:** aceito
- **Data:** 2026-11-19

## Contexto

O usuário quer um pet animado em pixel art, no clima dos pets e das classes musicais dos MMORPGs de que gosta, que acompanhe o Player e o Praticar. A arte tem que ser original: nada de personagens, sprites, nomes ou visual copiados de jogos existentes. O app é offline e AGPL, então a arte precisa ir no app e ter licença clara.

Entre três conceitos (um gatinho com piano de brinquedo, uma maestrina e uma diva ao piano), o usuário escolheu a diva ao piano. Também escolheu arte feita à mão. Um gerador externo (PixelLab) fica como plano B, só se a arte à mão não agradar, e só depois de conferir se os termos dele permitem usar a arte num app AGPL.

## Decisão

- **Personagem:** Ária, uma diva chibi de cabelo rosa e laço vermelho, num piano de cauda creme com detalhes dourados. Nome, desenho e paleta são do projeto.
- **Arte em código:** os sprites são linhas de caracteres de paleta em `src/lib/mascot/art.ts`, desenhadas à mão. O piano é desenhado com retângulos e linhas. Uma cena tem 80×58 pixels, é desenhada num `<canvas>` e ampliada 3× sem suavização (`image-rendering: pixelated`). Não há imagem, download nem rede.
- **Paleta própria:** as cores da arte ficam no próprio sprite, fora dos tokens de tema. Por isso a regra de "sem hex nos componentes" não vale aqui. O piano creme foi escolhido para aparecer bem nos temas claro e escuro.
- **Estados** (`src/lib/mascot/brain.ts`, máquina de estados pura e testada):
  - Laços: parada (`idle`, respira, pisca, cantarola às vezes), tocando junto quando o player toca (`play`, no ritmo de dois quadros por tempo do andamento atual), ouvindo durante o Praticar (`listen`) e dormindo depois de 2 minutos sem atividade (`sleep`, com "Z" e bolha).
  - Reações rápidas, por cima do laço: `yay` a cada nota certa, `cheer` a cada 8 acertos seguidos e no fim de uma prática com 80% ou mais de acertos, `oops` em nota errada ou perdida, e `wake` ao acordar. Prioridade: `oops` > `cheer` > `wake` > `yay`. Uma reação menor não interrompe uma maior.
  - Clicar na Ária acorda ou faz ela dar um oi.
- **Entradas:** o componente só lê `player.playing`, `player.bpm`, `practice.running`, `practice.counts` e `practice.live`. Não muda nada no Praticar nem no player.
- **Lugar:** um cartão acima de "Partes", na coluna lateral do Player e do Praticar. Fica fora da área da partitura.
- **Desligar:** opção "Mascote (Ária)" em Configurações → Aparência, ligada por padrão e salva neste computador.
- **Movimento reduzido:** com `prefers-reduced-motion`, nenhum quadro se move. Cada estado mostra uma pose parada, e só a expressão muda com os eventos.
- **Economia:** a animação usa um `setTimeout` de 4 a 12 quadros por segundo. Ela para quando a tela do Player não está visível e só redesenha quando o quadro muda.

## Consequências

- Quem quiser mudar o visual edita texto, e a mudança aparece no diff. Para revisar, há um teste que desenha todos os quadros. Uma folha de prévia pode ser gerada com Node a partir de `art.ts`, que não usa DOM.
- A arte desenhada à mão é mais simples do que a de um gerador. Se o usuário não gostar, o plano B é o PixelLab, com os termos conferidos antes. Nesse caso, este ADR é atualizado, com a licença dos assets em `THIRD_PARTY_LICENSES.md`.
- Novas reações (por exemplo, para métricas ou lições de teoria) são novos estados em `brain.ts` e poses em `art.ts`.
