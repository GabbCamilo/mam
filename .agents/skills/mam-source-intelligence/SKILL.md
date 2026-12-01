---
name: mam-source-intelligence
description: Governança do SourceRegistry, estados de autorização de fontes e SourceHealthMonitor passivo no MAM.
---

# 1. Nome
`mam-source-intelligence`

# 2. Objetivo
Garantir que toda fonte conhecida possua contrato declarado, ciclo de vida explícito de autorização e monitoramento passivo de saúde.

# 3. Quando utilizar
Ao cadastrar, validar, desativar ou monitorar fontes no `SourceRegistry` e no `SourceHealthMonitor`.

# 4. Contexto arquitetural
Módulo `mam-source-integration` (`registry`, `health`, `connectors.rs`), persistido em `fontes_registro` no SQLite e em `System/connectors/sites.json`.

# 5. Procedimentos
1. Classificar toda fonte em um dos 6 estados: `validada`, `indisponivel_temporaria`, `candidata`, `incompativel`, `sem_autorizacao`, `desativada`.
2. Manter fontes recém-descobertas em `candidata` (inativas para coleta automática).
3. Registrar métricas de saúde (latência, erros HTTP, mudança estrutural) exclusivamente de forma passiva sobre requisições reais.

# 6. Ferramentas e tecnologias pertinentes
- Rust (`mam-source-integration`), SQLite (`mam-database`), `connectors/default_sites.json`.

# 7. Restrições
- Não executar varreduras agressivas em background.
- Não ativar conectores automaticamente sem validação.

# 8. Critérios de qualidade
- Contratos versionados e compatibilidade explícita com a versão do MAM.

# 9. Critérios de validação
- Testes de transição de estados e bloqueio de coleta em fontes `candidata` / `sem_autorizacao`.

# 10. Referências internas
- `openspec/changes/global-discovery-network/specs/source-registry-and-health/spec.md`
