# Spec: external-network-and-ssrf

## ADDED Requirements

### Requirement: Complete SSRF and Redirect Protection Across All Fetchers
Todos os extratores, clientes HTTP de conectores, atualizador remoto e navegador CDP (`web_reader.py`) MUST validar destinos contra SSRF antes da conexão e após redirecionamentos.

#### Scenario: Extrator ou CDP recebe URL apontando para loopback ou rede privada
- **WHEN** uma URL literal ou resolvida por DNS apontar para `127.0.0.0/8`, `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`, `169.254.0.0/16`, `::1` ou esquema não-HTTP/HTTPS
- **THEN** a requisição SHALL ser bloqueada antes da conexão e registrada no log de auditoria sanitizado.

### Requirement: Mandatory Integrity Verification on Remote Connector Updates
`GerenciadorConectores::atualizar_remoto` MUST exigir HTTPS na URL de manifesto/catálogo e validar SHA-256 obrigatório do catálogo baixado.

#### Scenario: Manifesto remoto sem campo `sha256` válido
- **WHEN** `atualizar_remoto` receber manifesto sem `sha256` ou com hash divergente
- **THEN** a atualização SHALL ser abortada mantendo o catálogo anterior intacto.
