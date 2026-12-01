---
name: mam-security-architecture
description: Arquitetura de segurança, fronteiras de confiança, menor privilégio e validação de superfícies Tauri/CBZ/SQLite/Bridge no MAM.
---

# MAM Security Architecture

## Escopo e Responsabilidades
- Governar fronteiras de confiança entre Frontend, Backend Rust, Extension Bridge, SQLite e sistema de arquivos local.
- Garantir menor privilégio, CSP estrita no WebView Tauri, proteção contra ZIP bombs e atomicidade de escrita.

## Regras Obrigatórias
- Todo dado vindo de Frontend, extensão, conector ou AI Engine é **não confiável** até validação no backend Rust.
- Arquivos `.cbz`/`.zip` DEVEM usar `enclosed_name()` e aplicar limites explícitos de bytes por entrada, bytes totais descompactados e número máximo de entradas.
- `tauri.conf.json` DEVE definir CSP restritiva (`csp` não nulo) sem `unsafe-eval`.
- Tokens da Extension Bridge (`bridge.json`) não devem ser expostos em logs e devem ter permissões restritas de arquivo quando suportado pelo SO.
- Nenhuma funcionalidade portátil offline (Windows/Linux, SSD externo) pode ser quebrada por mecanismos de segurança.

## Critérios de Validação
- Testes unitários de ZIP bomb, path traversal, CSP configurada e validação de caminhos relativos.
