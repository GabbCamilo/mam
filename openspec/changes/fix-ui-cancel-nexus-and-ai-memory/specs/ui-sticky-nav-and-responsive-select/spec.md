# Specification: ui-sticky-nav-and-responsive-select

## ADDED Requirements

### Requirement: Barra de navegação superior fixa durante rolagem
A barra de navegação `.mam-nav-bar` (contendo `+ Importar URL`, `Biblioteca`, `Fontes & Importação`, `Log de Downloads`, `Transferência & Sync` e `AI Engine`) SHALL permanecer fixa no topo da viewport (`position: sticky; top: 0`) enquanto o usuário rola o conteúdo das abas.
Os containers ancestrais (`html`, `body`, `#root`, `.mam-shell`) MUST NOT usar `overflow-x: hidden` de forma que bloqueie `position: sticky`, utilizando `overflow-x: clip`.

#### Scenario: Rolagem na aba Biblioteca mantém barra de opções visível
- **WHEN** o usuário rola a lista de obras na aba `Biblioteca` para baixo
- **THEN** a barra `.mam-nav-bar` permanece visível no topo da janela sem ser rolada para fora da tela

### Requirement: Contenção responsiva do seletor de mangá alvo na importação
O seletor `<select>` de "Mangá existente" no modal de importação de capítulo único SHALL ajustar-se à largura disponível do modal sem ultrapassar os limites da janela mesmo com títulos longos ou janela reduzida.

#### Scenario: Título longo no seletor de mangá existente em janela estreita
- **WHEN** o usuário seleciona `Mangá existente` em uma janela com largura reduzida e há obras com títulos extensos
- **THEN** o elemento `<select>` permanece contido dentro do modal, truncando o texto excedente com reticências sem gerar transbordamento horizontal
