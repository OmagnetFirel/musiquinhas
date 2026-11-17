# 0001 — Registrar decisões de arquitetura em ADRs

- **Status:** aceito
- **Data:** 2026-11-17

## Contexto

O projeto é open source e será desenvolvido em fases, possivelmente por várias pessoas. Decisões como licença, stack e formato de dados precisam ter o porquê registrado, não só o resultado.

## Decisão

Cada decisão técnica relevante vira um ADR curto em `docs/adr/NNNN-titulo.md`, numerado em sequência e seguindo o [modelo](0000-template.md). Um ADR aceito não é reescrito: se a decisão mudar, cria-se um novo ADR que o substitui.

## Consequências

- Novos contribuidores entendem o raciocínio sem ter que garimpar o histórico do git.
- Toda mudança estrutural ganha um pequeno custo de escrita, que é intencional.
