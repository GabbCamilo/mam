# Specification: ai-orchestration

## ADDED Requirements

### Requirement: Orquestração híbrida local sem invenção de dados e sem dependência de modelos
O AI Engine (`Python` + `ONNX Runtime` via `JSON-RPC 2.0` sobre stdio) SHALL auxiliar na interpretação de consultas, variantes de títulos, classificação estrutural e recomendação de associações com evidências e confiança, MUST NOT inventar URLs/capítulos/fontes e SHALL funcionar mesmo sem modelos de IA instalados.

#### Scenario: Funcionamento integral sem modelos .onnx ou .pt instalados
- **WHEN** o usuário realiza pesquisa federada em um ambiente sem modelos de IA baixados
- **THEN** o sistema opera normalmente usando o pipeline determinístico e fallback heurístico em CPU

#### Scenario: Recomendação de associação preserva evidências
- **WHEN** o AI Engine sugere que dois registros pertencem à mesma obra
- **THEN** a resposta inclui a lista de evidências verificáveis e o score de confiança sem fundir registros sem validação
