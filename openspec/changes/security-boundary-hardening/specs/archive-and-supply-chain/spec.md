# Spec: archive-and-supply-chain

## ADDED Requirements

### Requirement: Bounded CBZ/ZIP Reading Against ZIP Bombs
`mam-archive` e `mam-chapter` MUST impor limites máximos de quantidade de entradas e tamanho descompactado ao abrir ou ler páginas de arquivos `.cbz`.

#### Scenario: Arquivo CBZ com entrada ou contagem excessiva
- **WHEN** um `.cbz` possuir entrada maior que o limite por página ou quantidade de entradas acima do limite seguro
- **THEN** a leitura SHALL abortar com erro explícito sem exaurir a memória do processo.

### Requirement: Tauri WebView CSP and Python Supply Chain Pinning
O aplicativo Tauri MUST definir `csp` restritiva em `tauri.conf.json` e o `ai-engine` MUST possuir dependências com versões e hashes fixados para instalação offline/auditável.

#### Scenario: Auditoria de configuração Tauri e dependências Python
- **WHEN** `tauri.conf.json` e o arquivo de lock Python forem inspecionados
- **THEN** `app.security.csp` SHALL estar definido (não `null`) e as dependências Python SHALL estar fixadas.
