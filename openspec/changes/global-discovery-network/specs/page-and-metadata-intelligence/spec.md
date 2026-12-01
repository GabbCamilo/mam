# Specification: page-and-metadata-intelligence

## ADDED Requirements

### Requirement: Reconhecimento estruturado de páginas
O componente `PageIntelligence` SHALL classificar páginas analisadas em `obra`, `volume`, `capitulo`, `busca`, `ruido_irrelevante` ou `insuficiente_ambiguo` usando sinais determinísticos e apoio opcional do AI Engine, sem assumir layout único.

#### Scenario: Página de ruído não é tratada como obra ou capítulo
- **WHEN** uma URL aponta para página institucional, erro ou conteúdo sem metadados nem estrutura de leitura
- **THEN** o classificador identifica a página como `ruido_irrelevante` ou `insuficiente_ambiguo` e evita extração indevida

### Requirement: Normalização canônica de metadados
O `MetadataIntelligence` SHALL normalizar título original, títulos alternativos, título traduzido, autores, artistas, sinopse, idioma, ano, editora, identificadores externos, volumes e capítulos para um formato canônico independente da fonte.

#### Scenario: Obra com títulos alternativos em múltiplos idiomas
- **WHEN** fontes distintas retornam títulos em japonês romanizado, inglês e português para o mesmo registro
- **THEN** o normalizador preserva todos os títulos alternativos e identificadores externos no registro canônico
