---
name: mam-page-recognition
description: Classificação estrutural de páginas (obra, volume, capítulo, busca, ruído) com métodos determinísticos e apoio do AI Engine.
---

# 1. Nome
`mam-page-recognition`

# 2. Objetivo
Definir regras determinísticas e assistidas por IA para classificar páginas web antes da extração de metadados ou capítulos.

# 3. Quando utilizar
Ao implementar ou ajustar `PageIntelligence`, parsers HTML, extratores e classificação estrutural no `ai-engine`.

# 4. Contexto arquitetural
Opera entre `mam-source-integration::extractors` (Rust) e `ai-engine/mam_ai_engine/web_reader.py` (Python via JSON-RPC 2.0).

# 5. Procedimentos
1. Avaliar sinais determinísticos primeiro (padrão de URL, OpenGraph/JSON-LD, densidade de links de capítulo, sequência de imagens de leitura).
2. Classificar em `obra`, `volume`, `capitulo`, `busca`, `ruido_irrelevante` ou `insuficiente_ambiguo`.
3. Acionar `classify_page_type` no AI Engine apenas quando sinais determinísticos forem inconclusivos.

# 6. Ferramentas e tecnologias pertinentes
- Rust (`mam-source-integration`), Python (`ai-engine/mam_ai_engine`), JSON-RPC 2.0 stdio.

# 7. Restrições
- Não assumir layout único entre sites.
- Tratar HTML/DOM externo sempre como dado não confiável.

# 8. Critérios de qualidade
- Alta precisão na rejeição de páginas de ruído (login, termos, erros) sem falsos positivos.

# 9. Critérios de validação
- Fixtures HTML heterogêneas testando cada categoria de página.

# 10. Referências internas
- `openspec/changes/global-discovery-network/specs/page-and-metadata-intelligence/spec.md`
