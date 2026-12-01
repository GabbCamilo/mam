# Specification: federated-discovery

## ADDED Requirements

### Requirement: Pesquisa federada multi-fonte sem dependência de URL manual
O `DiscoveryOrchestrator` e o `FederatedSearchEngine` SHALL permitir pesquisar obras por título, título alternativo, autor ou identificador externo consultando múltiplas fontes compatíveis e autorizadas, mantendo intacta a busca existente do MangaDex, o extrator modular e a entrada manual de URL/HTML.

#### Scenario: Consulta por título distribui busca e isola falha parcial
- **WHEN** o usuário pesquisa uma obra por título e uma das fontes autorizadas retorna timeout ou erro HTTP 5xx
- **THEN** o `FederatedSearchEngine` aplica retry controlado apenas na fonte com falha transitória e apresenta os resultados consolidados das demais fontes válidas

#### Scenario: Preservação do fluxo manual e do MangaDex
- **WHEN** o usuário opta por informar uma URL manual ou consultar diretamente o MangaDex
- **THEN** o sistema executa o extrator modular ou a integração MangaDex existente sem regressão funcional

### Requirement: Interface de pesquisa federada com controle do usuário
A interface de pesquisa SHALL permitir filtrar por idioma, tipo de publicação e fontes selecionadas, comparar registros externos equivalentes, identificar fontes indisponíveis e encaminhar capítulos autorizados ao pipeline de arquivamento `.cbz` + SHA-256.

#### Scenario: Usuário escolhe fontes e compara registros equivalentes
- **WHEN** resultados de múltiplas fontes são retornados para a mesma obra
- **THEN** a interface exibe a procedência, pontuação de confiança e permite adicionar a obra à biblioteca ou selecionar capítulos autorizados para arquivamento
