# 0005 — Persistência em SQLite com costura para sincronização

- **Status:** aceito
- **Data:** 2026-11-17

## Contexto

Tudo precisa funcionar offline, e a sincronização com a nuvem virá depois. Os dados são de um único usuário, mas há relações entre partituras, sessões e marcos.

## Decisão

- **SQLite** via `rusqlite` com o feature `bundled`, para não depender do SQLite do sistema. O banco fica em `<app_data_dir>/musiquinhas.db`, em modo WAL e com `foreign_keys = ON`.
- **Migrations versionadas e só para frente**, controladas por `PRAGMA user_version` (`crates/storage/src/migrations.rs`). Cada migration roda numa transação, e uma migration já publicada nunca é editada.
- **Toda entidade** tem:
  - `id`: **UUID v7**, ordenado por tempo, o que é bom para índices e para mesclar dados na sincronização;
  - `created_at` e `updated_at`;
  - `deleted_at`, para **soft delete**: listagens filtram `deleted_at IS NULL`, mas a linha continua lá para lixeira e sincronização.
- Datas são gravadas como **RFC 3339 UTC com nanossegundos de largura fixa** (`2026-03-01T12:00:00.000000000Z`). A largura fixa faz `ORDER BY` textual coincidir com a ordem cronológica.

## Consequências

- Uma sincronização futura pode usar `updated_at` e `deleted_at` com a estratégia "última escrita vence" sem mudar o esquema.
- Entidades soft-deleted ocupam espaço até uma limpeza explícita, que ainda vai ser definida.
- Os dados ficam acessíveis só a partir do processo Rust. O front não acessa o banco diretamente.
