---
name: mam-connector-engineering
description: Engenharia de conectores extensíveis, contratos declarativos, isolamento de falhas e segurança contra SSRF/código arbitrário.
---

# 1. Nome
`mam-connector-engineering`

# 2. Objetivo
Padronizar a criação, versionamento e manutenção de conectores seguros e determinísticos no MAM.

# 3. Quando utilizar
Ao adicionar novos conectores declarativos, adaptar APIs públicas (ex.: MangaDex) ou evoluir contratos de conectores.

# 4. Contexto arquitetural
`connectors/default_sites.json`, `System/connectors/sites.json`, `backend/source-integration/src/connectors.rs` e `api_executor.rs`.

# 5. Procedimentos
1. Definir manifesto declarativo com versão, domínios, capacidades e limites de taxa.
2. Priorizar APIs oficiais e feeds documentados sobre scraping.
3. Aplicar validação de URL (`http`/`https`), bloqueio SSRF, limite de redirecionamentos e validação de entradas/saídas.

# 6. Ferramentas e tecnologias pertinentes
- Rust (`mam-source-integration`), JSON Schema declarativo, `reqwest`.

# 7. Restrições
- Proibida execução de código arbitrário vindo de fontes externas.
- Proibida instalação automática de conectores sem validação.
- Proibido contorno de DRM, autenticação, paywall ou CAPTCHA.

# 8. Critérios de qualidade
- Atualização não-destrutiva preservando conectores aprendidos pelo usuário.

# 9. Critérios de validação
- Testes de contrato, SSRF e compatibilidade com versão do MAM.

# 10. Referências internas
- `openspec/changes/global-discovery-network/specs/source-registry-and-health/spec.md`
- `openspec/changes/global-discovery-network/specs/discovery-security/spec.md`
