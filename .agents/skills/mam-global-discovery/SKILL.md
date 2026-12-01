---
name: mam-global-discovery
description: Orquestração da rede de descoberta federada no MAM (DiscoveryOrchestrator, FederatedSearchEngine e preservação dos fluxos existentes).
---

# 1. Nome
`mam-global-discovery`

# 2. Objetivo
Padronizar o projeto e a evolução do `DiscoveryOrchestrator` e do `FederatedSearchEngine` para coordenar consultas multi-fonte sem quebrar MangaDex, extrator modular ou entrada manual de URL.

# 3. Quando utilizar
Ao projetar, implementar ou revisar fluxos de pesquisa federada, consolidação de resultados, concorrência controlada, timeout, retry com backoff e isolamento de falhas parciais.

# 4. Contexto arquitetural
Atua em `backend/source-integration` (`DiscoveryOrchestrator`, `FederatedSearchEngine`), expondo contratos via `backend/interface` e `backend/src-tauri` para a UI em `backend/frontend`.

# 5. Procedimentos
1. Receber consulta (título, título alternativo, autor ou ID externo) e consultar o `SourceRegistry`.
2. Filtrar apenas fontes no estado `validada` e respeitar seleção do usuário.
3. Executar buscas com semáforo (`max_concorrencia`), timeout individual e retry exponencial apenas para erros transitórios.
4. Consolidar resultados via `MetadataIntelligence` e `WorkIdentityResolver` sem descartar resultados válidos em falhas parciais.
5. Encaminhar downloads autorizados apenas às interfaces de `SourceIntegrationManager` e `RegistroExtratores`.

# 6. Ferramentas e tecnologias pertinentes
- Rust (`tokio`, `reqwest`, `serde`), `mam-source-integration`, `mam-interface`, React + TypeScript.

# 7. Restrições
- Nunca executar coleta irrestrita da internet.
- Nunca remover entrada manual de URL, HTML ou MangaDex.
- Nunca contornar DRM, paywalls ou CAPTCHA.

# 8. Critérios de qualidade
- Isolamento total de falhas por fonte; ausência de bloqueios no loop principal da UI; logs sem credenciais.

# 9. Critérios de validação
- Testes unitários simulando múltiplas fontes, timeout, retry e falha parcial passando em `cargo test`.

# 10. Referências internas
- `openspec/changes/global-discovery-network/specs/federated-discovery/spec.md`
- `openspec/changes/global-discovery-network/design.md`
