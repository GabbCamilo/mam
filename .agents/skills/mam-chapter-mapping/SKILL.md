---
name: mam-chapter-mapping
description: Mapeamento de capítulos e volumes entre fontes distintas considerando segmentação, especiais, extras, idioma e edição.
---

# 1. Nome
`mam-chapter-mapping`

# 2. Objetivo
Relacionar capítulos equivalentes entre fontes distintas sem presumir que numeração idêntica implica conteúdo idêntico.

# 3. Quando utilizar
Ao implementar ou evoluir `ChapterMapping`, detecção de duplicatas entre fontes e organização híbrida de volumes.

# 4. Contexto arquitetural
Módulo `mam-chapter` e tabela `capitulos_mapeamento` em `mam-database`.

# 5. Procedimentos
1. Registrar `id_capitulo_externo`, `numero_texto`, `volume_texto`, `edicao`, `tipo_capitulo`, `idioma` e `data_publicacao`.
2. Distinguir capítulos normais, fracionados (`10.1`, `10.2`), especiais, extras e edições distintas.
3. Manter a estrutura interna da biblioteca independente da numeração particular de cada fonte.

# 6. Ferramentas e tecnologias pertinentes
- Rust (`mam-chapter`, `mam-database`), SQLite.

# 7. Restrições
- Não sobrescrever capítulos existentes silenciosamente quando houver divergência de edição/idioma.

# 8. Critérios de qualidade
- Rastreabilidade clara de equivalências e preservação de versões distintas.

# 9. Critérios de validação
- Testes com capítulos fracionados, extras e idiomas diferentes.

# 10. Referências internas
- `openspec/changes/global-discovery-network/specs/work-identity-and-chapter-mapping/spec.md`
