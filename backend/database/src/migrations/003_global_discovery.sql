-- Migração 003: Infraestrutura de Descoberta Global, Identidade Multi-Fonte,
-- Mapeamento de Capítulos, Índice Offline, Cache e Histórico de Pesquisas.
-- Todos os registros são portáteis (sem caminhos absolutos da máquina).

CREATE TABLE IF NOT EXISTS fontes_registro (
    id TEXT PRIMARY KEY,
    nome TEXT NOT NULL,
    dominio TEXT,
    estado TEXT NOT NULL DEFAULT 'candidata',
    autorizada INTEGER NOT NULL DEFAULT 0,
    contrato_json TEXT NOT NULL,
    versao_conector TEXT NOT NULL,
    ultima_verificacao TEXT
);

CREATE TABLE IF NOT EXISTS obras_fontes (
    id TEXT PRIMARY KEY,
    obra_id TEXT NOT NULL,
    fonte_id TEXT NOT NULL,
    id_externo TEXT NOT NULL,
    url_externa TEXT,
    confianca REAL NOT NULL DEFAULT 1.0,
    metodo_associacao TEXT NOT NULL,
    evidencias_json TEXT NOT NULL DEFAULT '[]',
    criado_em TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (obra_id) REFERENCES obras(id) ON DELETE CASCADE,
    UNIQUE(fonte_id, id_externo)
);

CREATE TABLE IF NOT EXISTS associacoes_historico (
    id TEXT PRIMARY KEY,
    obra_id TEXT NOT NULL,
    fonte_id TEXT NOT NULL,
    id_externo TEXT NOT NULL,
    acao TEXT NOT NULL, -- vinculada | desvinculada | rejeitada
    detalhes_json TEXT,
    criado_em TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS capitulos_mapeamento (
    id TEXT PRIMARY KEY,
    capitulo_id TEXT NOT NULL,
    fonte_id TEXT NOT NULL,
    id_capitulo_externo TEXT NOT NULL,
    numero_texto TEXT NOT NULL,
    volume_texto TEXT,
    edicao TEXT,
    tipo_capitulo TEXT NOT NULL DEFAULT 'normal', -- normal | especial | extra | omake
    idioma TEXT,
    url_origem TEXT,
    data_publicacao TEXT,
    FOREIGN KEY (capitulo_id) REFERENCES capitulos(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS indice_descoberta_offline (
    id TEXT PRIMARY KEY,
    titulo_normalizado TEXT NOT NULL,
    titulos_alt_json TEXT NOT NULL DEFAULT '[]',
    autores_json TEXT NOT NULL DEFAULT '[]',
    metadados_json TEXT NOT NULL DEFAULT '{}',
    fontes_json TEXT NOT NULL DEFAULT '[]',
    atualizado_em TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS cache_descoberta (
    chave_hash TEXT PRIMARY KEY,
    categoria TEXT NOT NULL, -- busca_federada | metadados_obra | saude_fonte
    payload_json TEXT NOT NULL,
    expira_em TEXT NOT NULL,
    criado_em TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS historico_pesquisas (
    id TEXT PRIMARY KEY,
    consulta TEXT NOT NULL,
    filtros_json TEXT,
    total_resultados INTEGER NOT NULL DEFAULT 0,
    modo TEXT NOT NULL DEFAULT 'online', -- online | offline
    criado_em TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_obras_fontes_obra ON obras_fontes(obra_id);
CREATE INDEX IF NOT EXISTS idx_associacoes_hist_obra ON associacoes_historico(obra_id);
CREATE INDEX IF NOT EXISTS idx_cap_mapeamento_cap ON capitulos_mapeamento(capitulo_id);
CREATE INDEX IF NOT EXISTS idx_indice_offline_titulo ON indice_descoberta_offline(titulo_normalizado);
CREATE INDEX IF NOT EXISTS idx_cache_descoberta_expira ON cache_descoberta(expira_em);
