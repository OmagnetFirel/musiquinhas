# 0008 — SoundFont padrão: GeneralUser GS

- **Status:** aceito
- **Data:** 2026-11-17

## Contexto

O synth (rustysynth) precisa de um SoundFont General MIDI. As opções avaliadas foram:

| SoundFont | Tamanho | Licença | Qualidade |
|---|---|---|---|
| GeneralUser GS 2.0.3 | 32 MB | própria, permissiva (uso e redistribuição livres) | muito boa |
| FluidR3_GM | 141 MB | MIT | boa |
| TimGM6mb | 6 MB | GPL-2.0+ | modesta |

O rustysynth só lê `.sf2`. Ele não lê `.sf3`, a versão comprimida, então não dá para encolher o arquivo.

## Decisão

- O app empacota o **GeneralUser GS v2.0.3** no instalador, como recurso do Tauri (`soundfonts/GeneralUser-GS.sf2`), junto com o texto da licença.
- O arquivo **não vai para o git** (`*.sf2` está no `.gitignore`). O script `pnpm fetch:soundfont` baixa a versão fixada pelo commit `684543d5` do repositório oficial do autor (`mrbumpy409/GeneralUser-GS`) e confere o **SHA-256** (`9575028c…cfe`). O CI roda o mesmo script antes do build.
- O SoundFont é carregado numa thread separada. Enquanto ele carrega, o stream de áudio já está aberto e em silêncio, então a janela abre sem esperar.

## Consequências

- Os 32 MB consomem boa parte da meta de instalador abaixo de 40 MB (Fase 7). Se a meta apertar, a saída é empacotar um SF menor e oferecer o GeneralUser GS como módulo opcional, usando a mesma costura de download dos módulos de OMR.
- A licença pede que não se faça link direto para os downloads do site do autor. Como o app distribui uma cópia local, a exigência está atendida.
- A licença foi registrada no `THIRD_PARTY_LICENSES.md`.
