---
name: mam-archive-provenance
description: Rastreabilidade de procedência, vínculo com pipeline CBZ/SHA-256 e histórico de associações no MAM.
---

# 1. Nome
`mam-archive-provenance`

# 2. Objetivo
Preservar a procedência completa de cada obra, vínculo externo e capítulo arquivado através do pipeline atômico CBZ + SHA-256.

# 3. Quando utilizar
Ao integrar resultados da descoberta federada com arquivamento, criação de `.cbz`, logs de operações e consulta de procedência na UI.

# 4. Contexto arquitetural
`mam-archive`, `mam-chapter`, `mam-database` (`obras_fontes`, `capitulos_mapeamento`, `integridade_arquivo`, `historico_operacoes`).

# 5. Procedimentos
1. Registrar fonte de origem, identificador externo, URL de origem e método de associação antes/durante o arquivamento.
2. Gravar `.cbz` atomicamente (`mam_tmp` + `rename`) com hash SHA-256 em `integridade_arquivo`.
3. Expor consulta de procedência sem alterar arquivos `.cbz` originais.

# 6. Ferramentas e tecnologias pertinentes
- Rust (`mam-archive`, `sha2`, `zip`), SQLite.

# 7. Restrições
- Nunca arquivar conteúdo de fonte não autorizada.
- Nunca modificar `.cbz` original durante revisões de IA ou atualizações de metadados.

# 8. Critérios de qualidade
- Auditoria completa de origem e integridade por capítulo.

# 9. Critérios de validação
- Testes de criação atômica `.cbz`, SHA-256 e consulta de procedência.

# 10. Referências internas
- `openspec/changes/global-discovery-network/specs/offline-indexing-and-provenance/spec.md`
