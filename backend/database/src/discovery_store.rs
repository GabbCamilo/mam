//! Camada de Indexação Offline (`indice_descoberta_offline`), Cache Persistente
//! com políticas de TTL (`cache_descoberta`) e Histórico de Pesquisas.
//!
//! Todos os registros são portáteis (sem caminhos absolutos de máquina),
//! permitindo uso integral em SSD externo entre Windows e Linux.

use chrono::{DateTime, Duration, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::operations::DbResult;
use crate::Database;

/// Categorias de cache com políticas de TTL padrão diferenciadas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CacheCategory {
    BuscaFederada,
    MetadadosObra,
    SaudeFonte,
}

impl CacheCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::BuscaFederada => "busca_federada",
            Self::MetadadosObra => "metadados_obra",
            Self::SaudeFonte => "saude_fonte",
        }
    }

    /// TTL padrão em segundos por categoria.
    pub fn ttl_segundos_padrao(&self) -> i64 {
        match self {
            Self::BuscaFederada => 900,    // 15 minutos
            Self::MetadadosObra => 86_400, // 24 horas
            Self::SaudeFonte => 300,       // 5 minutos
        }
    }
}

/// Registro retornado pelo índice de descoberta offline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfflineDiscoveryEntry {
    pub id: String,
    pub titulo_normalizado: String,
    pub titulos_alt_json: String,
    pub autores_json: String,
    pub metadados_json: String,
    pub fontes_json: String,
    pub atualizado_em: String,
}

fn normalizar_titulo_indice(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

impl Database {
    /// Insere ou atualiza um registro no `indice_descoberta_offline`.
    pub async fn indexar_registro_offline(
        &self,
        id: &str,
        titulo: &str,
        titulos_alt_json: &str,
        autores_json: &str,
        metadados_json: &str,
        fontes_json: &str,
    ) -> DbResult<()> {
        let titulo_norm = normalizar_titulo_indice(titulo);
        let agora = Utc::now().to_rfc3339();
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT INTO indice_descoberta_offline
                (id, titulo_normalizado, titulos_alt_json, autores_json, metadados_json, fontes_json, atualizado_em)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
                titulo_normalizado = excluded.titulo_normalizado,
                titulos_alt_json = excluded.titulos_alt_json,
                autores_json = excluded.autores_json,
                metadados_json = excluded.metadados_json,
                fontes_json = excluded.fontes_json,
                atualizado_em = excluded.atualizado_em",
            params![
                id,
                titulo_norm,
                titulos_alt_json,
                autores_json,
                metadados_json,
                fontes_json,
                agora
            ],
        )?;
        Ok(())
    }

    /// Pesquisa offline sobre registros indexados (título normalizado, alternativos ou autores).
    pub async fn pesquisar_indice_offline(
        &self,
        consulta: &str,
        limite: usize,
    ) -> DbResult<Vec<OfflineDiscoveryEntry>> {
        let termo = normalizar_titulo_indice(consulta);
        let padrao = format!("%{termo}%");
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare(
            "SELECT id, titulo_normalizado, titulos_alt_json, autores_json, metadados_json, fontes_json, atualizado_em
             FROM indice_descoberta_offline
             WHERE (?1 = '' OR titulo_normalizado LIKE ?2 OR lower(titulos_alt_json) LIKE ?2 OR lower(autores_json) LIKE ?2)
             ORDER BY
                CASE WHEN titulo_normalizado = ?1 THEN 0
                     WHEN titulo_normalizado LIKE (?1 || '%') THEN 1
                     ELSE 2 END,
                atualizado_em DESC
             LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![termo, padrao, limite as i64], |row| {
            Ok(OfflineDiscoveryEntry {
                id: row.get(0)?,
                titulo_normalizado: row.get(1)?,
                titulos_alt_json: row.get(2)?,
                autores_json: row.get(3)?,
                metadados_json: row.get(4)?,
                fontes_json: row.get(5)?,
                atualizado_em: row.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Reconstrói o `indice_descoberta_offline` a partir das obras locais e seus vínculos de fontes,
    /// mantendo apenas caminhos relativos portáteis.
    pub async fn reconstruir_indice_offline(&self) -> DbResult<usize> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare(
            "SELECT id, titulo, caminho_relativo, COALESCE(origem, '') FROM obras",
        )?;
        let obras: Vec<(String, String, String, String)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        let mut total = 0usize;
        let agora = Utc::now().to_rfc3339();
        for (id, titulo, caminho_pasta, fonte_origem) in obras {
            let mut stmt_f = conn.prepare(
                "SELECT fonte_id, id_externo FROM obras_fontes WHERE obra_id = ?1",
            )?;
            let mut fontes: Vec<String> = stmt_f
                .query_map(params![id], |row| {
                    let fid: String = row.get(0)?;
                    let eid: String = row.get(1)?;
                    Ok(format!("{fid}:{eid}"))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            if fontes.is_empty() && !fonte_origem.trim().is_empty() {
                fontes.push(fonte_origem);
            }

            let titulo_norm = normalizar_titulo_indice(&titulo);
            let metadados_json = format!(
                r#"{{"titulo":"{}","caminho_pasta":"{}"}}"#,
                titulo.replace('"', "\\\""),
                caminho_pasta.replace('\\', "/").replace('"', "\\\"")
            );
            let fontes_json = format!(
                "[{}]",
                fontes
                    .iter()
                    .map(|f| format!("\"{}\"", f.replace('"', "\\\"")))
                    .collect::<Vec<_>>()
                    .join(",")
            );

            conn.execute(
                "INSERT INTO indice_descoberta_offline
                    (id, titulo_normalizado, titulos_alt_json, autores_json, metadados_json, fontes_json, atualizado_em)
                 VALUES (?1, ?2, '[]', '[]', ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET
                    titulo_normalizado = excluded.titulo_normalizado,
                    metadados_json = excluded.metadados_json,
                    fontes_json = excluded.fontes_json,
                    atualizado_em = excluded.atualizado_em",
                params![id, titulo_norm, metadados_json, fontes_json, agora],
            )?;
            total += 1;
        }
        Ok(total)
    }

    /// Grava entrada em `cache_descoberta` com política de TTL por categoria (ou override explícito).
    pub async fn gravar_cache_descoberta(
        &self,
        chave_hash: &str,
        categoria: CacheCategory,
        payload_json: &str,
        ttl_override_segundos: Option<i64>,
    ) -> DbResult<()> {
        let ttl = ttl_override_segundos.unwrap_or_else(|| categoria.ttl_segundos_padrao());
        let agora = Utc::now();
        let expira_em = (agora + Duration::seconds(ttl)).to_rfc3339();
        let criado_em = agora.to_rfc3339();
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT INTO cache_descoberta (chave_hash, categoria, payload_json, expira_em, criado_em)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(chave_hash) DO UPDATE SET
                categoria = excluded.categoria,
                payload_json = excluded.payload_json,
                expira_em = excluded.expira_em,
                criado_em = excluded.criado_em",
            params![chave_hash, categoria.as_str(), payload_json, expira_em, criado_em],
        )?;
        Ok(())
    }

    /// Consulta entrada válida em `cache_descoberta`; se expirada, remove e retorna `None`.
    pub async fn consultar_cache_descoberta(&self, chave_hash: &str) -> DbResult<Option<String>> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare(
            "SELECT payload_json, expira_em FROM cache_descoberta WHERE chave_hash = ?1",
        )?;
        let mut rows = stmt.query_map(params![chave_hash], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let Some(row) = rows.next().transpose()? else {
            return Ok(None);
        };
        drop(rows);
        drop(stmt);

        let expirou = DateTime::parse_from_rfc3339(&row.1)
            .map(|dt| dt.with_timezone(&Utc) <= Utc::now())
            .unwrap_or(true);
        if expirou {
            conn.execute(
                "DELETE FROM cache_descoberta WHERE chave_hash = ?1",
                params![chave_hash],
            )?;
            return Ok(None);
        }
        Ok(Some(row.0))
    }

    /// Invalida entradas de cache por categoria ou limpa todo o cache quando `None`.
    pub async fn invalidar_cache_categoria(
        &self,
        categoria: Option<CacheCategory>,
    ) -> DbResult<usize> {
        let conn = self.conn.lock().await;
        let removidos = match categoria {
            Some(cat) => conn.execute(
                "DELETE FROM cache_descoberta WHERE categoria = ?1",
                params![cat.as_str()],
            )?,
            None => conn.execute("DELETE FROM cache_descoberta", [])?,
        };
        Ok(removidos)
    }

    /// Remove todas as entradas já expiradas de `cache_descoberta`.
    pub async fn expurgar_cache_expirado(&self) -> DbResult<usize> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare("SELECT chave_hash, expira_em FROM cache_descoberta")?;
        let pares: Vec<(String, String)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        let agora = Utc::now();
        let mut removidos = 0usize;
        for (chave, expira_em) in pares {
            let expirou = DateTime::parse_from_rfc3339(&expira_em)
                .map(|dt| dt.with_timezone(&Utc) <= agora)
                .unwrap_or(true);
            if expirou {
                removidos += conn.execute(
                    "DELETE FROM cache_descoberta WHERE chave_hash = ?1",
                    params![chave],
                )?;
            }
        }
        Ok(removidos)
    }

    /// Registra uma pesquisa no histórico (`online` ou `offline`).
    pub async fn registrar_historico_pesquisa(
        &self,
        consulta: &str,
        filtros_json: Option<&str>,
        total_resultados: usize,
        modo: &str,
    ) -> DbResult<()> {
        let id = uuid::Uuid::new_v4().to_string();
        let agora = Utc::now().to_rfc3339();
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT INTO historico_pesquisas (id, consulta, filtros_json, total_resultados, modo, criado_em)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, consulta, filtros_json, total_resultados as i64, modo, agora],
        )?;
        Ok(())
    }

    /// Executa checkpoint WAL e `VACUUM` para recuperar espaço em disco no `database.db`.
    pub async fn compactar_banco(&self) -> DbResult<()> {
        let conn = self.conn.lock().await;
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mam_core::{CaminhoRelativo, ObraId};
    use std::env;

    async fn criar_db_teste() -> Database {
        let temp_dir = env::temp_dir().join(format!("mam_test_disc_{}", uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let db_path = temp_dir.join("database.db");
        Database::abrir(db_path, temp_dir).await.expect("abrir banco")
    }

    #[tokio::test]
    async fn migracao_003_e_pesquisa_offline_com_reconstrucao_portatil() {
        let db = criar_db_teste().await;
        let obra_id = ObraId::new();
        let caminho = CaminhoRelativo::from_str("Manga/Solo Leveling".to_string());
        db.criar_obra(
            obra_id,
            "Solo Leveling: Arise".to_string(),
            caminho,
            Some("mangadex".to_string()),
        )
        .await
        .unwrap();

        let reconstruidos = db.reconstruir_indice_offline().await.unwrap();
        assert_eq!(reconstruidos, 1);

        let achados = db.pesquisar_indice_offline("solo leveling", 10).await.unwrap();
        assert_eq!(achados.len(), 1);
        assert_eq!(achados[0].titulo_normalizado, "solo leveling arise");
        assert!(achados[0].metadados_json.contains("Manga/Solo Leveling"));
        assert!(!achados[0].metadados_json.contains("C:\\"));
    }

    #[tokio::test]
    async fn cache_ttl_expira_e_invalida_por_categoria() {
        let db = criar_db_teste().await;

        // Entrada válida
        db.gravar_cache_descoberta(
            "hash-valido",
            CacheCategory::MetadadosObra,
            r#"{"titulo":"Valido"}"#,
            Some(3600),
        )
        .await
        .unwrap();
        assert_eq!(
            db.consultar_cache_descoberta("hash-valido").await.unwrap().as_deref(),
            Some(r#"{"titulo":"Valido"}"#)
        );

        // Entrada já expirada
        db.gravar_cache_descoberta(
            "hash-expirado",
            CacheCategory::BuscaFederada,
            r#"{"titulo":"Expirado"}"#,
            Some(-10),
        )
        .await
        .unwrap();
        assert_eq!(db.consultar_cache_descoberta("hash-expirado").await.unwrap(), None);

        // Invalidação por categoria
        let removidos = db
            .invalidar_cache_categoria(Some(CacheCategory::MetadadosObra))
            .await
            .unwrap();
        assert_eq!(removidos, 1);
        assert_eq!(db.consultar_cache_descoberta("hash-valido").await.unwrap(), None);
    }
}
