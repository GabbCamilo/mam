# Design: fix-ui-cancel-nexus-and-ai-memory

## 1. Sticky Nav e Responsividade do `<select>`
- `overflow-x: hidden` em `html, body, #root` e `.mam-shell` quebra o posicionamento `position: sticky` em navegadores baseados em Chromium/WebView2. A troca para `overflow-x: clip` mantém o corte horizontal sem criar um scroll container.
- `.mam-nav-bar` recebe `position: sticky; top: 0; z-index: 40; backdrop-filter: blur(14px);`.
- Em grids CSS, colunas sem `minmax(0, 1fr)` expandem conforme o `min-content` de elementos `<select>` nativos. Definir `width: 100%; max-width: 100%; min-width: 0; overflow: hidden; text-overflow: ellipsis;` em `.mam-select` e `grid-template-columns: minmax(0, 1fr)` no wrapper garante contenção responsiva dentro de `.mam-modal`.

## 2. Ciclo de Vida de Cancelamento e Limpeza
- `SourceIntegrationManager::executar_arquivamento` passa a checar o sinal de cancelamento antes de baixar cada página (via `AtomicBool` ou leitura cooperativa), encerrando o capítulo imediatamente sem aguardar todas as páginas.
- `SourceIntegrationManager::limpar_operacoes_finalizadas` remove de `self.operacoes` apenas entradas com `concluida || cancelada`, preservando downloads em andamento ou pausados.
- O frontend invoca `source_limpar_operacoes_finalizadas` dentro de `handleLimparLog` e exibe `"Operação cancelada e capítulos removidos."` quando `grupo.cancelada && grupo.itens.length === 0`.

## 3. Extração Universal, Janela Assistida e Memória IA
- `eh_link_capitulo` e `eh_url_capitulo_direto` passam a incluir `/capitulo/`, `/capitulos/`, `/cap/`, `/ch/`.
- `extrair_urls_scripts` recebe `padroes_extra: &[String]`, decodifica `\"` além de `\/` e `\u002F`, e aplica tanto padrões nativos quanto ensinados.
- `extrair_capitulos_de_html_com_padroes` ganha varredura de `data-href`, `data-url`, `data-link`, `onclick` e `seletor_link` aprendido.
- `ConectorUniversal::correlacionar_link` passa a expor `seletor_link` em `RotaCorrelacionada`.
- `GerenciadorMemoriaIA` recebe reforço automático (`registrar_sucesso` / `registrar_falha`) ao concluir `descobrir_capitulos_por_link_com_biblioteca` e `extrair_paginas`.
