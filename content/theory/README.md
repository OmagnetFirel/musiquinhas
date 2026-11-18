# Lições de teoria e história

Cada arquivo `NN-nome.md` desta pasta é uma lição da tela **Teoria**. O número dá a ordem do arquivo, e o resto do nome vira o identificador da lição (`03-intervalos.md` → `intervalos`).

As lições entram no app no momento do build: não há download nem rede.

O formato completo, com o frontmatter e os componentes interativos (teclado, pauta, intervalos, círculo de quintas, campo harmônico, progressão e linha do tempo), está documentado em [CONTRIBUTING.md](../../CONTRIBUTING.md#lições-de-teoria).

Para conferir uma lição nova, rode `pnpm test`. O teste valida:

- os metadados e os pré-requisitos;
- as opções de cada componente;
- se cada exemplo em partitura é desenhado pelo Verovio e tem todos os compassos completos.
