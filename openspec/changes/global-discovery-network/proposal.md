# Proposal: global-discovery-network

## Problema Atual
A partir da auditoria do repositório `MAM`, observa-se que o sistema já possui base sólida de gerenciamento local (`mam-database`, `mam-library`, `mam-chapter`, `mam-archive`, `mam-storage`, `mam-transfer`), leitor CBZ, AI Engine local (`JSON-RPC 2.0` sobre stdio), ponte para extensão web (`extension/`), conectores declarativos (`connectors/default_sites.json` + `System/connectors/sites.json`) e busca integrada no MangaDex (`Fonte`) + síntese de APIs (`api_executor.rs`). Contudo:
1. A busca por texto é centrada em uma única fonte por vez (`mangadex` ou `universal` com suporte parcial a APIs sintetizadas), sem federação paralela, consolidação ou deduplicação entre múltiplas fontes autorizadas.
2. A identidade das obras no SQLite depende essencialmente de `titulo` e `caminho_relativo`, sem tabela dedicada de registros externos, sinônimos, autores, identificadores externos ou resolução de homônimos.
3. Capítulos de fontes distintas são comparados apenas por numeração inteira (`duplicatas.rs`), sem mapear segmentação divergente, especiais/extras, edição ou procedência detalhada por arquivo.
4. O catálogo de conectores não possui um registro formal com ciclo de vida de saúde (`Source Health Monitor`), estados de autorização (`candidata`, `validada`, `indisponível`, `incompatível`, `sem autorização`, `desativada`) nem contratos de capacidade estruturados.
5. Não existe índice offline dedicado para resultados de descoberta federada, histórico de pesquisa persistente nem cache com políticas explícitas de expiração por categoria.

## Objetivo
Evoluir o MAM para uma **Rede Global de Descoberta Federada (`global-discovery-network`)**, permitindo que o usuário pesquise obras por título, títulos alternativos, autor ou identificador externo através de múltiplas fontes compatíveis e autorizadas, com normalização de metadados, resolução segura de identidade de obras, mapeamento de capítulos, coordenação híbrida por IA local e base offline portátil.

## Motivação e Benefícios
- **Descoberta sem dependência de URL manual:** pesquisar por metadados em múltiplas fontes autorizadas simultaneamente, preservando a entrada manual de URL/HTML/lista ordenada como fluxo complementar.
- **Consistência de identidade:** associar uma mesma obra a múltiplas fontes sem fundir obras homônimas automaticamente quando houver ambiguidade.
- **Confiabilidade e rastreabilidade:** registrar procedência, nível de confiança, histórico de associações e estado de saúde dos conectores.
- **Portabilidade e operação offline:** manter metadados, índices locais e histórico pesquisáveis em SSD externo sem depender de internet ou modelos de IA instalados.

## Escopo
- Auditoria técnica da versão atual e matriz de capacidades.
- Especificação e design dos 8 componentes da arquitetura de descoberta global (`Discovery Orchestrator`, `Source Registry`, `Federated Search Engine`, `Page Intelligence`, `Metadata Intelligence`, `Work Identity Resolver`, `Chapter Mapping`, `Source Health Monitor`).
- Orquestração híbrida com o AI Engine local (`Rust` + `Python` + `ONNX Runtime` via `JSON-RPC 2.0`).
- Modelo de dados SQLite portátil (caminhos relativos), políticas de cache e operação offline.
- Requisitos de segurança (allowlist, SSRF, validação de URL/MIME/tamanho, tratamento de dados externos como não confiáveis).
- Plano incremental em 11 fases (Fase 0 a Fase 10) e criação das 10 skills de desenvolvimento em `.agents/skills/`.

## Fora de Escopo
- Contorno de DRM, autenticação, paywalls, CAPTCHA ou controles técnicos de acesso.
- Coleta irrestrita da internet ou execução arbitrária de código fornecido por fontes externas.
- Dependência obrigatória de APIs de IA em nuvem ou de modelos pesados para pesquisa básica.
- Criação de ADRs nesta fase e implementação integral do código neste change inicial.

## Riscos
- **Falsos positivos na fusão de obras:** mitigado por limiares explícitos de confiança e revisão manual obrigatória para homônimos/ambiguidades.
- **Instabilidade ou mudança estrutural de fontes externas:** mitigado por isolamento de falhas por fonte, timeout/backoff, monitoramento não agressivo e degradação graciosa.
- **Impacto em hardware de referência (i7-6700K / 16 GB RAM):** mitigado por concorrência controlada, cache limitado e processamento incremental em CPU.

## Compatibilidade com a Arquitetura Atual
A proposta preserva integralmente: busca MangaDex, conectores declarativos existentes, extrator modular (`RegistroExtratores`), entrada manual de URL/HTML/lista ordenada, download sequencial, criação atômica de `.cbz` com SHA-256, SQLite local com caminhos relativos, Leitor CBZ, AI Engine local, Transferência & Sync e empacotamento portátil Windows/Linux.
