# Specification: universal-extractor-and-ai-memory

## ADDED Requirements

### Requirement: Suporte completo a padrões `/capitulo/`, scripts SPA e seletores aprendidos
O extrator universal (`extractors/mod.rs`) SHALL reconhecer URLs de capítulos contendo `/capitulo/`, `/capitulos/`, `/cap/` e `/ch/`, propagar padrões aprendidos (`padroes_extra`) e `seletor_link` para a varredura de `<a href>`, `<script>` (incluindo payloads Next.js/RSC com aspas escapadas) e atributos `data-href`/`data-url`/`data-link`/`onclick`.

#### Scenario: Descoberta de capítulos em obra com links `/capitulo/`
- **WHEN** o usuário importa uma URL de obra como `https://www.nexusmangas.com/obra/tensei-shitara-slime-datta-ken` cujos capítulos seguem `/capitulo/<slug>/<numero>` (em `<a>`, `<script>` ou `data-href`)
- **THEN** o extrator reconhece os links de capítulo e extrai o número do capítulo correspondente

### Requirement: Reforço automático da memória progressiva da IA interna
O sistema SHALL atualizar `System/connectors/ai_memory.json` automaticamente com reforço positivo (`registrar_sucesso`) quando um padrão de URL ou seletor extrair capítulos/páginas com sucesso em descobertas reais, e registrar falha (`registrar_falha`) quando um padrão candidato não produzir resultados.

#### Scenario: Aprendizado contínuo após extração bem-sucedida
- **WHEN** `descobrir_capitulos_por_link_com_biblioteca` encontra capítulos utilizando um padrão aprendido ou nativo
- **THEN** a memória `ai_memory.json` incrementa a contagem de acertos (`hits`) daquele padrão para o domínio correspondente
