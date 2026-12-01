# Specification: offline-indexing-and-provenance

## ADDED Requirements

### Requirement: Indexação offline, cache persistente e portabilidade em SSD
O sistema SHALL persistir metadados descobertos, índices de pesquisa offline, relações entre fontes e histórico de pesquisas no SQLite local utilizando exclusivamente caminhos relativos à raiz da biblioteca, garantindo funcionamento offline sobre dados já indexados em Windows e Linux.

#### Scenario: Pesquisa offline sobre registros previamente indexados
- **WHEN** o computador está sem acesso à internet e o usuário pesquisa uma obra já indexada
- **THEN** operações remotas são desabilitadas e a pesquisa local retorna os registros do `indice_descoberta_offline` e da biblioteca

#### Scenario: Portabilidade integral ao mover o SSD entre computadores
- **WHEN** a pasta da biblioteca no SSD externo é aberta em outro computador Windows ou Linux
- **THEN** todos os índices, metadados, procedências e arquivos `.cbz` continuam íntegros sem caminhos absolutos

### Requirement: Rastreabilidade completa de procedência
Cada obra e arquivo `.cbz` arquivado SHALL manter registro consultável de procedência (fonte de origem, URL/identificador externo, data e validação SHA-256).

#### Scenario: Consulta de procedência de arquivo arquivado
- **WHEN** o usuário inspeciona um capítulo arquivado na biblioteca
- **THEN** o sistema exibe a fonte de origem, identificador externo associado e estado de integridade SHA-256
