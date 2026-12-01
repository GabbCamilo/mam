# Specification: source-registry-and-health

## ADDED Requirements

### Requirement: Registro formal de fontes e estados de autorização
O `SourceRegistry` SHALL catalogar cada fonte com contrato declarado (identificador, domínio, tipo de conteúdo, idiomas, capacidades de pesquisa/leitura/metadados, versão, limites e condições de uso) e distinguir os estados `validada`, `indisponivel_temporaria`, `candidata`, `incompativel`, `sem_autorizacao` e `desativada`.

#### Scenario: Fonte recém-descoberta permanece inativa até validação
- **WHEN** uma fonte desconhecida é descoberta ou referenciada
- **THEN** ela é registrada no estado `candidata` e MUST NOT ser utilizada para coleta automática até validação explícita

#### Scenario: Bloqueio de código remoto arbitrário
- **WHEN** uma fonte externa disponibiliza scripts ou definições não validadas
- **THEN** o sistema MUST NOT executar código arbitrário nem instalar conectores automaticamente

### Requirement: Monitoramento passivo de saúde de fontes
O `SourceHealthMonitor` SHALL registrar disponibilidade, latência, erros e indícios de mudança estrutural a partir das requisições reais executadas, without aggressive background polling.

#### Scenario: Degradação marcada após falhas consecutivas
- **WHEN** uma fonte validada falha repetidamente dentro da janela configurada
- **THEN** seu estado operacional é atualizado para `indisponivel_temporaria` preservando o restante da rede federada
