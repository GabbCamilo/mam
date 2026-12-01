---
name: mam-metadata-resolution
description: Normalização canônica de metadados e resolução segura de identidade de obras (WorkIdentityResolver) evitando fusão de homônimos.
---

# 1. Nome
`mam-metadata-resolution`

# 2. Objetivo
Normalizar metadados de múltiplas fontes e resolver a identidade de obras sem depender apenas do título e sem fundir homônimos indevidamente.

# 3. Quando utilizar
Ao implementar `MetadataIntelligence`, `WorkIdentityResolver`, deduplicação multi-fonte ou revisão manual de ambiguidades.

# 4. Contexto arquitetural
Reside em `mam-library` e `mam-database` (`obras_fontes`, `associacoes_historico`), recebendo registros normalizados de `mam-source-integration`.

# 5. Procedimentos
1. Normalizar título principal, títulos alternativos/traduzidos, autores, artistas, idioma, ano, editora e IDs externos.
2. Calcular score de associação ponderando IDs externos > título+autor+idioma > similaridade textual.
3. Bloquear fusão automática na zona de ambiguidade (`revisao_pendente`) e registrar histórico de associações.

# 6. Ferramentas e tecnologias pertinentes
- Rust (`mam-library`, `mam-database`), SQLite.

# 7. Restrições
- Nunca fundir automaticamente obras homônimas com autores/anos divergentes.
- Permitir desfazer associações (`split`).

# 8. Critérios de qualidade
- Toda associação preserva origem, confiança e evidências.

# 9. Critérios de validação
- Testes cobrindo títulos alternativos, mesma obra em 2+ fontes e bloqueio de homônimos.

# 10. Referências internas
- `openspec/changes/global-discovery-network/specs/work-identity-and-chapter-mapping/spec.md`
