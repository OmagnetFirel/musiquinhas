# 0004 — Organização em crates e domínio sem I/O

- **Status:** aceito
- **Data:** 2026-11-17

## Contexto

O app combina áudio em tempo real, importação com processos externos, banco local e uma interface web. Misturar isso dificulta testar as regras de domínio e trocar implementações, como o banco local pela sincronização com a nuvem no futuro.

## Decisão

| Crate | Responsabilidade | Pode fazer I/O? |
|---|---|---|
| `musiquinhas-core` | entidades e regras puras | **não**: nem relógio, nem disco, nem rede |
| `musiquinhas-audio` | sequenciador, synth, metrônomo, microfone | sim (dispositivos de áudio) |
| `musiquinhas-import` | MusicXML, PDF → OMR, OCR, classificador | sim (arquivos, sidecars) |
| `musiquinhas-storage` | SQLite, migrations, **traits de repositório** | sim (banco) |
| `musiquinhas-practice` | comparação tocado × esperado, métricas | não, recebe dados prontos |
| `musiquinhas-desktop` | adaptador Tauri: comandos, eventos, estado | sim |

Regras:

- O horário entra como parâmetro (`EntityMeta::new_at(now)`), e o fuso, como função (`minutes_per_day(.., to_local_date)`).
- Quem consome dados depende de traits como `ScoreRepository`, nunca do SQLite diretamente.
- `src-tauri` não contém regra de negócio, só adapta e transporta.
- `unsafe_code = "deny"` no workspace. Uma exceção pontual, se o áudio precisar, exige justificativa no código.

## Consequências

- O domínio é testável com dados fixos e sem mocks de sistema.
- Implementar a sincronização com a nuvem vira criar novas implementações dos traits de repositório.
- Há um pouco de código de conversão entre camadas, como nos tipos `Raw*` do storage.
