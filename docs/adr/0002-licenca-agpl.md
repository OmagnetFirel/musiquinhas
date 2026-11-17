# 0002 — Licença do app: AGPL-3.0-or-later

- **Status:** aceito
- **Data:** 2026-11-17

## Contexto

O app precisa ser aberto e gratuito. As opções eram GPL-3.0 e AGPL-3.0. O motor de OMR (Audiveris) é AGPL-3.0, e o plano prevê uma nuvem opcional no futuro.

## Decisão

O código do Musiquinhas é publicado sob **GNU AGPL-3.0-or-later** (SPDX `AGPL-3.0-or-later`), declarada no `LICENSE`, em cada `Cargo.toml` e nos `package.json`.

O Audiveris roda como **processo separado** (sidecar), sem ligação estática nem dinâmica com o app. Mesmo assim, a licença do app é compatível com a dele.

## Consequências

- Se um dia houver um serviço de nuvem derivado do código, quem o operar terá de oferecer o código-fonte aos usuários. Isso protege o caráter aberto do projeto.
- Dependências precisam ser compatíveis com a AGPL-3.0. MIT, Apache-2.0, BSD, LGPL, GPL-3.0 e AGPL-3.0 servem. Licenças fora dessa lista exigem discussão.
- Algumas empresas evitam código AGPL. Isso é aceitável, porque o público-alvo são músicos e não integradores.
