# Specification: nexusmangas-connector

## ADDED Requirements

### Requirement: Conector nativo e extração de listas virtualizadas sem href
O sistema SHALL incluir o conector `nexusmangas` em `connectors/default_sites.json` e extrair capítulos de cards sem `href` (`Cap. <N>` / `Capítulo <N>` em elementos `cursor-pointer`) combinados ao slug da obra, evitando retornar apenas o botão `"Ler Agora"` (Capítulo 1).

#### Scenario: HTML de nexusmangas.com com botão Ler Agora e lista virtualizada
- **WHEN** `extrair_capitulos_de_html` recebe `https://www.nexusmangas.com/obra/tensei-shitara-slime-datta-ken` e o HTML com `Ler Agora` (`/capitulo/.../1`) mais cards `div.cursor-pointer` (`Cap. 148`, `Cap. 147`, ...)
- **THEN** o extrator retorna os capítulos da lista (`148`, `147`, ...) com suas URLs `/capitulo/tensei-shitara-slime-datta-ken/<N>` e títulos extraídos
