# 0019 — Praticar uma mão de cada vez

- **Status:** aceito
- **Data:** 2026-11-18

## Contexto

Em partes escritas em mais de uma pauta (piano, órgão, harpa), o músico quer estudar a mão direita, a esquerda ou as duas. Enquanto ele estuda uma mão, o app deve tocar a outra.

## Decisão

- No Praticar, quando a parte tem mais de uma pauta, aparece o seletor **Mãos**:
  - **As duas**;
  - **Direita**, a pauta de cima;
  - **Esquerda**, a pauta de baixo.
- As notas avaliadas são só as da pauta escolhida (`selectHand` em `lib/practice/hands.ts`). Só a trilha dessa pauta fica muda; o app toca as outras.
- **Pauta → trilha:** o MIDI do Verovio tem uma trilha por pauta, de cima para baixo, e as trilhas de uma parte têm o nome dela. A pauta *i* da parte é a trilha *i* do grupo. O teste `crates/audio/tests/staff_tracks.rs` garante essa ordem com flauta + piano de duas pautas.
- **Fallback:** se a quantidade de pautas e de trilhas não bater, a escolha é ignorada e a parte inteira é praticada.
- A sessão registra a mão no campo do instrumento (por exemplo, "Piano (Piano acústico) · Mão direita"). As métricas continuam por partitura.

## Consequências

- Com três pautas ou mais (órgão com pedaleira), "Direita" é a primeira pauta e "Esquerda" é a última. As do meio só entram em "As duas".
- Uma voz da mão esquerda escrita na pauta de cima conta como mão direita. O app segue a pauta, não a mão indicada na partitura.
