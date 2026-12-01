# Specification: work-identity-and-chapter-mapping

## ADDED Requirements

### Requirement: Resolução de identidade de obras sem fusão indevida de homônimos
O `WorkIdentityResolver` SHALL associar múltiplos registros externos à mesma obra usando identificadores externos, títulos alternativos, autores e idioma, e MUST NOT fundir automaticamente obras homônimas ou com ambiguidade relevante.

#### Scenario: Mesma obra em múltiplas fontes é associada
- **WHEN** dois registros externos compartilham identificador confiável ou alta correspondência de título + autor + idioma
- **THEN** ambos são vinculados ao mesmo `ObraId` preservando procedência, confiança e histórico da associação

#### Scenario: Obras homônimas permanecem separadas para revisão manual
- **WHEN** duas obras possuem o mesmo título mas autores ou anos divergentes (zona de ambiguidade)
- **THEN** o sistema mantém os registros separados, sinaliza `revisao_pendente` e solicita confirmação manual ao usuário

### Requirement: Mapeamento flexível de capítulos entre fontes
O `ChapterMapping` SHALL relacionar capítulos entre fontes considerando identificador externo, numeração, título, volume, idioma, edição, data de publicação e capítulos especiais/extras, without assuming identical numbering means identical content.

#### Scenario: Capítulos com segmentação ou numeração divergente
- **WHEN** uma fonte publica um capítulo em duas partes (`10.1`, `10.2`) e outra como capítulo único ou extra
- **THEN** o mapeamento preserva os metadados de cada fonte de forma independente da numeração particular
