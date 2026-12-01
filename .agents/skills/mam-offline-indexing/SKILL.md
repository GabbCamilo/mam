---
name: mam-offline-indexing
description: Base offline portátil em SQLite com caminhos relativos, cache com TTL e pesquisa local sem internet no MAM.
---

# 1. Nome
`mam-offline-indexing`

# 2. Objetivo
Assegurar que metadados descobertos, índices locais e histórico de pesquisas permaneçam portáteis em SSD externo e pesquisáveis sem internet.

# 3. Quando utilizar
Ao criar migrações SQLite, tabelas de índice/cache ou fluxos de pesquisa offline.

# 4. Contexto arquitetural
`backend/database` (`migrations/`, `operations.rs`), `backend/storage` (`cache.rs`) e `System/database.db`.

# 5. Procedimentos
1. Armazenar exclusivamente caminhos relativos à raiz da biblioteca (`CaminhoRelativo`).
2. Aplicar políticas explícitas de TTL e invalidação por categoria no `cache_descoberta`.
3. Manter `indice_descoberta_offline` separado do cache volátil e nunca substituir arquivos `.cbz` por cache.

# 6. Ferramentas e tecnologias pertinentes
- SQLite (`rusqlite`), `mam-database`, `mam-storage`, migrações versionadas.

# 7. Restrições
- Nunca gravar caminhos absolutos da máquina no banco.
- Desativar apenas consultas remotas quando offline.

# 8. Critérios de qualidade
- Reconstrução de índices idempotente e recuperação segura após interrupções.

# 9. Critérios de validação
- Testes de portabilidade entre diretórios distintos, migração SQLite e consulta offline.

# 10. Referências internas
- `openspec/changes/global-discovery-network/specs/offline-indexing-and-provenance/spec.md`
