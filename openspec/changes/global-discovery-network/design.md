# Design: global-discovery-network

## 1. Arquitetura Proposta

A `global-discovery-network` atua como uma camada de expansão sobre o workspace Rust modular (`mam-source-integration`, `mam-database`, `mam-library`, `mam-ai-engine`, `mam-interface`) e o processo auxiliar Python (`ai-engine/`), sem criar microsserviços e mantendo comunicação exclusiva via comandos/eventos Tauri e JSON-RPC 2.0 sobre stdio.

```mermaid
flowchart TB
    UI["Frontend React + TypeScript<br/>(Pesquisa Federada + URL Manual)"] -->|Tauri Commands| IF["mam-interface"]
    IF --> DO["Discovery Orchestrator<br/>(Rust)"]
    DO --> SR["Source Registry &<br/>Health Monitor"]
    DO --> FSE["Federated Search Engine<br/>(Concorrência, Retry, Cache)"]
    DO <-->|JSON-RPC 2.0 stdio| AI["AI Engine (Python)<br/>ONNX Runtime / Heurística"]
    FSE --> CON["Conectores Autorizados<br/>(MangaDex, APIs, Web, Extrator Modular)"]
    CON --> PI["Page Intelligence<br/>(Obra / Volume / Capítulo / Ruído)"]
    PI --> MI["Metadata Intelligence<br/>(Normalização)"]
    MI --> WIR["Work Identity Resolver<br/>(Equivalência & Homônimos)"]
    WIR --> CM["Chapter Mapping<br/>(Segmentação, Idioma, Edição)"]
    WIR --> DB[("SQLite Local Portátil<br/>+ Índice Offline + Proveniência")]
    CM --> ARQ["Pipeline Existente:<br/>Download Sequencial + CBZ + SHA-256"]
```

---

## 2. Responsabilidades dos Módulos

### 2.1 Discovery Orchestrator (`mam-source-integration::discovery`)
- Recebe consultas estruturadas ou em linguagem natural do usuário.
- Consulta o `Source Registry` para selecionar apenas fontes ativas, compatíveis e autorizadas.
- Opcionalmente aciona o AI Engine (`interpret_query`) para extrair variantes de título, autor ou IDs externos quando disponível (degradando graciosamente para parser determinístico se não houver IA/modelos).
- Coordena o `Federated Search Engine`, consolida resultados via `Metadata Intelligence`, `Work Identity Resolver` e `Chapter Mapping`, e encaminha ações de arquivamento autorizadas ao `SourceIntegrationManager` / `RegistroExtratores`.

### 2.2 Source Registry (`mam-source-integration::registry`)
- Unifica conectores nativos (`connectors/default_sites.json`), conectores aprendidos/do usuário (`System/connectors/sites.json`) e fontes programáticas (`Fonte` como `MangaDexFonte`).
- Mantém estado explícito por fonte: `validada`, `indisponivel_temporaria`, `candidata`, `incompativel`, `sem_autorizacao`, `desativada`.
- Armazena contrato declarado: `id`, `nome`, `dominio`, `tipo_conteudo`, `idiomas`, `metodos_pesquisa`, `capacidades_leitura`, `capacidades_metadados`, `versao_conector`, `compatibilidade_mam`, `limites_taxa`, `condicoes_uso`, `ultima_verificacao`.
- Fontes descobertas automaticamente entram sempre como `candidata` e permanecem inativas para coleta até validação explícita.

### 2.3 Federated Search Engine (`mam-source-integration::federated_search`)
- Executa consultas paralelas controladas por semáforo (`max_concorrencia` configurável, padrão `4` para preservar CPU/rede no i7-6700K) ou sequenciais por domínio quando o limite da fonte exigir.
- Aplica timeout por fonte, retry com backoff exponencial + jitter apenas em falhas transitórias (`429`, `5xx`, timeout de rede) e deduplicação de consultas em voo.
- Isola falhas parciais: erros em uma fonte registram telemetria no `Source Health Monitor` sem impedir a exibição dos resultados válidos das demais.

### 2.4 Page Intelligence (`mam-source-integration::page_intel` + `ai-engine`)
- Classifica páginas em `obra`, `volume`, `capitulo`, `busca`, `ruido_irrelevante` ou `insuficiente_ambiguo`.
- Combina sinais determinísticos (URL, OpenGraph/JSON-LD, densidade de links de capítulo, presença de imagens sequenciais de leitura) com classificação estrutural assistida pelo AI Engine (`classify_page_type`).

### 2.5 Metadata Intelligence (`mam-library::metadata` / `mam-source-integration`)
- Normaliza registros heterogêneos em um modelo canônico: `titulo_principal`, `titulos_alternativos[]`, `titulos_traduzidos[]`, `autores[]`, `artistas[]`, `sinopse`, `idiomas[]`, `ano`, `editora`, `identificadores_externos[]` (`fonte_id`, `id_externo`), `volumes[]`, `capitulos[]`.

### 2.6 Work Identity Resolver (`mam-library::identity`)
- Relaciona registros externos à identidade interna (`ObraId`) sem depender apenas do título.
- Sinais ponderados: identificadores externos compartilhados (peso máximo), correspondência normalizada de título + títulos alternativos, coincidência de autor/artista, ano e idioma.
- **Regra de segurança:** obras homônimas ou com score em zona cinzenta (`0.55 <= score < 0.85`) **nunca** são fundidas automaticamente; são marcadas como `revisao_pendente` com evidências explícitas para decisão manual do usuário, preservando histórico de associações e permitindo desfazer (`split`).

### 2.7 Chapter Mapping (`mam-chapter::mapping`)
- Relaciona capítulos de múltiplas fontes considerando `id_externo`, `numero_decimal/inteiro`, `titulo`, `volume`, `idioma`, `edicao`, `data_publicacao`, `tipo` (`normal`, `especial`, `extra`, `omake`) e segmentação (`partes`/split).
- Mantém o catálogo interno independente da numeração particular de cada fonte.

### 2.8 Source Health Monitor (`mam-source-integration::health`)
- Registra passivamente métricas de requisições reais: latência média, taxa de sucesso/erro, mudanças estruturais (0 capítulos quando esperado > 0), compatibilidade de versão e estado operacional.
- Nunca executa varreduras agressivas em background; respeita rate limits e janelas mínimas entre verificações.

---

## 3. Orquestração Híbrida por IA Local

- **Rust:** coordenação, estado, concorrência, validação SSRF, persistência SQLite e regras determinísticas.
- **Python (`ai-engine/`):** interpretação de consulta em linguagem natural, sugestão de variantes de título, desambiguação semântica e recomendação de associação de registros via JSON-RPC 2.0 sobre stdio.
- **Inferência:** `ONNX Runtime` prioritário (CPU obrigatório, GPU opcional), `PyTorch` complementar, **zero** dependência obrigatória de nuvem e operação integralmente funcional mesmo sem modelos `.onnx`/`.pt` instalados (fallback heurístico determinístico).
- **Regra de integridade:** a IA nunca inventa URLs, capítulos ou fontes; toda recomendação retorna `evidencias[]` e `confianca`.

---

## 4. Modelo de Dados SQLite, Cache e Estratégia Offline (Portátil)

Novas tabelas planejadas em migração versionada (`003_global_discovery.sql`), mantendo **100% de caminhos relativos** à raiz da biblioteca:

1. `fontes_registro` (`id`, `nome`, `dominio`, `estado`, `autorizada`, `contrato_json`, `versao_conector`, `ultima_verificacao`)
2. `obras_fontes` (`id`, `obra_id`, `fonte_id`, `id_externo`, `url_externa`, `confianca`, `metodo_associacao`, `evidencias_json`, `criado_em`) — índice único `(fonte_id, id_externo)`
3. `associacoes_historico` (`id`, `obra_id`, `fonte_id`, `id_externo`, `acao` [`vinculada`|`desvinculada`|`rejeitada`], `detalhes_json`, `criado_em`)
4. `capitulos_mapeamento` (`id`, `capitulo_id`, `fonte_id`, `id_capitulo_externo`, `numero_texto`, `volume_texto`, `edicao`, `tipo_capitulo`, `idioma`, `url_origem`, `data_publicacao`)
5. `indice_descoberta_offline` (`id`, `titulo_normalizado`, `titulos_alt_json`, `autores_json`, `metadados_json`, `fontes_json`, `atualizado_em`)
6. `cache_descoberta` (`chave_hash`, `categoria`, `payload_json`, `expira_em`, `criado_em`)
7. `historico_pesquisas` (`id`, `consulta`, `filtros_json`, `total_resultados`, `modo` [`online`|`offline`], `criado_em`)

### Políticas de Cache e Offline
- `busca_federada`: TTL padrão `6 horas` (invalidável manualmente).
- `metadados_obra`: TTL padrão `7 dias` (preservado indefinidamente no `indice_descoberta_offline` para consulta offline).
- `saude_fonte`: TTL `30 minutos`.
- **Modo offline:** quando não há conectividade, operações remotas são desabilitadas de forma clara na UI, enquanto `indice_descoberta_offline`, `obras_fontes` e o catálogo local continuam totalmente pesquisáveis. Cache nunca substitui o `.cbz` arquivado.

---

## 5. Segurança e Responsabilidade

- Validação estrita de URLs (`http://` / `https://`), bloqueio de loopback/redes privadas/link-local contra SSRF (`127.0.0.0/8`, `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`, `169.254.0.0/16`, `::1`, `fc00::/7`) nas requisições de descoberta externa.
- Limite de redirecionamentos (`<= 5`), validação de `Content-Type` / magic bytes e limites de tamanho de resposta.
- Logs sanitizados (sem tokens/cookies/credenciais).
- Conteúdo externo tratado como dado não confiável (sem execução de código remoto, sem instalação automática de conectores, sem contorno de DRM/paywall/CAPTCHA).

---

## 6. Planejamento Incremental (Fases 0 a 10)

| Fase | Objetivo | Dependências | Componentes Afetados | Complexidade |
|---|---|---|---|---|
| **FASE 0** | Auditoria e inventário (concluída neste change) | — | Todos | Baixa |
| **FASE 1** | Contratos de fontes, `SourceRegistry` e normalização | F0 | `source-integration`, `connectors/` | Média |
| **FASE 2** | `FederatedSearchEngine` usando conectores existentes + MangaDex | F1 | `source-integration`, `interface` | Média |
| **FASE 3** | Migração `003` + `WorkIdentityResolver` e deduplicação segura | F1, F2 | `database`, `library` | Alta |
| **FASE 4** | `PageIntelligence` (determinístico + assistido por IA) | F1 | `source-integration`, `ai-engine` | Média |
| **FASE 5** | `ChapterMapping` (segmentação, extras, idiomas, edições) | F3 | `chapter`, `database` | Média |
| **FASE 6** | Orquestração híbrida pelo AI Engine (`DiscoveryOrchestrator`) | F2, F3, F4 | `ai-engine`, `source-integration` | Alta |
| **FASE 7** | Indexação offline, cache persistente e histórico de pesquisas | F3, F5 | `database`, `storage` | Média |
| **FASE 8** | `SourceHealthMonitor` passivo e UI de saúde de fontes | F1, F2 | `source-integration`, `frontend` | Baixa |
| **FASE 9** | Integração completa UI de Pesquisa Federada + pipeline CBZ/SHA-256 | F2..F8 | `frontend`, `interface`, `archive` | Média |
| **FASE 10** | Testes de carga/offline, otimização e empacotamento Win/Linux | F9 | `packaging/`, `.github/`, testes | Média |

Para cada fase, os critérios de aceitação, riscos e testes específicos estão detalhados nas `specs/` e em `tasks.md`.
