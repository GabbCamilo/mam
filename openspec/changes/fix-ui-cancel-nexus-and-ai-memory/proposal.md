# Proposal: fix-ui-cancel-nexus-and-ai-memory

## Why
Foram identificados quatro gargalos operacionais no uso contínuo do Manga Archive Manager (MAM):
1. Ao rolar a página na Biblioteca e demais abas, a barra de navegação superior (`.mam-nav-bar` com `+ Importar URL`, abas e `Log de Downloads`) desaparece do topo da janela.
2. No modal de importação de capítulo único, ao selecionar "Mangá existente", um `<select>` com títulos longos expande a coluna do grid para fora da janela quando a largura está reduzida.
3. Ao cancelar um conjunto de downloads e limpar o log, a operação permanece na memória do backend (`SourceIntegrationManager::operacoes`), continua reaparecendo no polling/atualização e exibe `"Aguardando conclusão do primeiro capítulo deste conjunto..."`, além de não abortar imediatamente o download de páginas em andamento.
4. Portais em português e SPAs modernas como `nexusmangas.com` (`/obra/...` → `/capitulo/...`) falham mesmo com Janela Assistida, HTML copiado e caminho ensinado porque `/capitulo/` não está nos padrões nativos, `extrair_urls_scripts` ignora padrões ensinados, `seletor_link` aprendido não é propagado no `ConectorUniversal`, `xhr_endpoints` capturados são descartados no frontend e `GerenciadorMemoriaIA` não reforça acertos/falhas automaticamente durante extrações reais.

## What Changes
- Tornar `.mam-nav-bar` fixa no topo (`position: sticky; top: 0; z-index: 40;`) e substituir `overflow-x: hidden` por `overflow-x: clip` nos ancestrais de layout.
- Conter `.mam-select` e containers grid/modal para truncar títulos longos sem estourar a viewport.
- Propagar cancelamento cooperativo durante o download de páginas, corrigir a mensagem de estado cancelado no Log e adicionar `source_limpar_operacoes_finalizadas` para remover operações concluídas/canceladas da memória do backend ao limpar o log.
- Expandir `extractors/mod.rs`, `universal.rs` e `capturar_janela_assistida_do_webview` para suportar `/capitulo/`, payloads RSC/Next.js, atributos `data-href`/`data-url`/`onclick`, `seletor_link` aprendido, `xhr_endpoints` e reforço automático de `ai_memory.json`.
- Estruturar o plano arquitetural da Extensão Web (Manifest V3) integrada ao MAM em `docs/architecture/web-extension-plan.md`.

## Out of Scope
- Implementação do código da extensão de navegador (Manifest V3) — apenas o plano arquitetural será estruturado nesta mudança.
