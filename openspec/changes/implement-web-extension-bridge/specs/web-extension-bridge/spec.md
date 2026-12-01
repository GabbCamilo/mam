# Specification: web-extension-bridge

## ADDED Requirements

### Requirement: Ponte local loopback autenticada para extensão web
O backend desktop SHALL iniciar um servidor HTTP local vinculado exclusivamente a `127.0.0.1`, protegido por token Bearer persistido em `System/bridge.json`, rejeitando requisições sem autorização válida com HTTP `401`.

#### Scenario: Requisição sem token válido é rejeitada
- **WHEN** um cliente envia `GET /v1/health` sem o cabeçalho `Authorization: Bearer <token>` correto
- **THEN** a ponte responde com HTTP `401 Unauthorized`

#### Scenario: Extensão autenticada consulta biblioteca e envia capítulo
- **WHEN** a extensão envia `POST /v1/import/chapter` com token válido, `url_capitulo` e lista de imagens ou HTML
- **THEN** o MAM cria o `.cbz` atomicamente na biblioteca e registra o capítulo no SQLite

### Requirement: Pareamento visível na interface desktop
A aba `Fontes & Importação` SHALL exibir a porta ativa da ponte local, o token de pareamento com ação de copiar e opção para rotacionar o token.

#### Scenario: Usuário copia porta e token para configurar a extensão
- **WHEN** o usuário abre `Fontes & Importação` → `Guia / Conectores`
- **THEN** visualiza `127.0.0.1:<porta>`, o token mascarado, botão para copiar e botão para gerar novo token
