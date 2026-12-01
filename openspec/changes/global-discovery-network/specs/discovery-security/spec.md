# Specification: discovery-security

## ADDED Requirements

### Requirement: Segurança de rede, validação de entradas e conformidade de acesso
As operações de descoberta e coleta SHALL validar URLs (`http`/`https`), aplicar proteção contra SSRF (bloqueando loopback e redes privadas em consultas externas), limitar redirecionamentos, validar tipos MIME e tamanho, sanitizar logs e tratar conteúdo externo como dado não confiável.

#### Scenario: Bloqueio de SSRF em consulta externa
- **WHEN** uma resposta externa ou redirecionamento aponta para `127.0.0.1`, `10.0.0.0/8`, `192.168.0.0/16` ou `169.254.0.0/16`
- **THEN** a requisição é bloqueada imediatamente com erro de segurança registrado sem credenciais

#### Scenario: Proibição de contorno de DRM, paywall ou CAPTCHA
- **WHEN** uma fonte exige autenticação paga, DRM ou desafio anti-bot
- **THEN** o sistema interrompe a coleta automática e MUST NOT implementar mecanismos de contorno
