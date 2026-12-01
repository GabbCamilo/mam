# Tasks: global-discovery-network

> Nota: Nesta etapa inicial (Auditoria, Especificação, Planejamento e Skills), as tarefas de implementação permanecem pendentes (`[ ]`) para execução incremental por fase após aprovação.

## FASE 0 — Auditoria e Inventário
- [x] Auditar módulos Rust (`backend/`), frontend (`backend/frontend/`), AI Engine (`ai-engine/`), conectores (`connectors/`), extensão (`extension/`), empacotamento (`packaging/`) e CI (`.github/workflows/`).
- [x] Produzir matriz de capacidades existentes, lacunas arquiteturais e change OpenSpec `global-discovery-network`.

## FASE 1 — Contratos de Fontes e Normalização de Resultados
- [x] Definir `SourceContract`, `SourceState` (`validada`, `indisponivel_temporaria`, `candidata`, `incompativel`, `sem_autorizacao`, `desativada`) e `SourceRegistry` em `mam-source-integration`.
- [x] Adaptar `MangaDexFonte`, conectores declarativos (`default_sites.json` / `sites.json`) e `RegistroExtratores` para expor capacidades e metadados normalizados (`MetadataRecord`).
- [x] Adicionar testes unitários de validação de contrato, estados de autorização e rejeição de fontes não validadas.

## FASE 2 — Pesquisa Federada com Conectores Existentes
- [x] Implementar `FederatedSearchEngine` com semáforo de concorrência controlada, timeout por fonte, retry com backoff exponencial e isolamento de falhas parciais.
- [x] Integrar `MangaDexFonte` e conectores autorizados com suporte a consulta por título, título alternativo, autor e identificador externo.
- [x] Adicionar testes simulando múltiplas fontes, timeout, falha parcial e preservação dos resultados válidos.

## FASE 3 — Identidade de Obras e Deduplicação
- [x] Criar migração SQLite `003_global_discovery.sql` com `obras_fontes`, `associacoes_historico`, `fontes_registro`, `capitulos_mapeamento`, `indice_descoberta_offline`, `cache_descoberta` e `historico_pesquisas` (sem caminhos absolutos).
- [x] Implementar `WorkIdentityResolver` em `mam-library` com pontuação por IDs externos, títulos alternativos, autores e idioma, bloqueando fusão automática de homônimos ambíguos.
- [x] Adicionar testes de associação multi-fonte, não-fusão de homônimos e histórico de vínculo/desvínculo.

## FASE 4 — Reconhecimento Estruturado de Páginas (`PageIntelligence`)
- [x] Implementar classificador determinístico de páginas (`obra`, `volume`, `capitulo`, `busca`, `ruido_irrelevante`, `insuficiente_ambiguo`) em `mam-source-integration`.
- [x] Adicionar método JSON-RPC `classify_page_type` no AI Engine Python com fallback determinístico quando sem modelos.
- [x] Testar reconhecimento com fixtures HTML diversas sem assumir layout único.

## FASE 5 — Mapeamento de Volumes e Capítulos (`ChapterMapping`)
- [x] Implementar `ChapterMapping` em `mam-chapter` suportando numeração fracionária/textual, volumes, idiomas, edições, extras e segmentação diferente entre fontes.
- [x] Persistir procedência por arquivo/capítulo (`capitulos_mapeamento`) consultável pela interface.
- [x] Testar equivalência e não-colisão de capítulos com numerações distintas.

## FASE 6 — Orquestração Assistida por IA
- [x] Implementar `DiscoveryOrchestrator` coordenando consultas híbridas entre `Rust` e `ai-engine` (`interpret_query`, `suggest_work_matches`) sem inventar URLs/capítulos.
- [x] Garantir funcionamento completo da pesquisa federada mesmo com AI Engine sem modelos `.onnx`/`.pt` instalados.
- [x] Testar degradação graciosa e rastreabilidade de confiança/evidências.

## FASE 7 — Indexação Offline e Cache Persistente
- [x] Implementar camada de `indice_descoberta_offline` e `cache_descoberta` com políticas de TTL por categoria e reconstrução de índices.
- [x] Garantir pesquisa offline sobre registros indexados e portabilidade integral em SSD externo (Windows/Linux).
- [x] Testar migração `003`, pesquisa offline e expiração/invalidação de cache.

## FASE 8 — Monitoramento de Saúde de Fontes (`SourceHealthMonitor`)
- [x] Implementar coleta passiva de latência, erros e mudanças estruturais em requisições reais (sem varreduras agressivas).
- [x] Expor estado operacional das fontes na interface administrativa de Fontes.

## FASE 9 — Experiência de Pesquisa Federada e Pipeline CBZ
- [x] Criar painel de Pesquisa Federada no frontend preservando a entrada manual de URL/HTML/lista ordenada e exibindo equivalências, procedência, revisão manual de ambiguidades e status de fontes.
- [x] Conectar seleção de capítulos autorizados ao pipeline existente de download sequencial, geração atômica `.cbz` e validação SHA-256.

## FASE 10 — Segurança, Otimização e Empacotamento Portátil
- [x] Aplicar validação SSRF (bloqueio de redes privadas/loopback em descoberta externa), limite de redirecionamentos, validação MIME/tamanho e sanitização de logs.
- [x] Validar desempenho no hardware de referência (CPU i7-6700K, 16 GB RAM, sem GPU obrigatória) e executar empacotamento portátil Windows e Linux.
