//! Monitoramento Passivo de Saúde de Fontes (`SourceHealthMonitor`).
//!
//! Coleta passivamente latência, erros e mudanças estruturais durante
//! requisições reais (sem varreduras agressivas ou polling em segundo plano).

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use chrono::Utc;
use serde::{Deserialize, Serialize};

/// Estado operacional inferido a partir de requisições reais.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceHealthStatus {
    Operacional,
    Degradada,
    Indisponivel,
}

/// Métricas passivas acumuladas para uma fonte.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceHealthMetrics {
    pub fonte_id: String,
    pub estado: SourceHealthStatus,
    pub total_requisicoes: u64,
    pub total_sucessos: u64,
    pub total_falhas: u64,
    pub falhas_consecutivas: u32,
    pub latencia_media_ms: u64,
    pub ultima_latencia_ms: u64,
    pub mudancas_estruturais_detectadas: u64,
    pub ultimo_erro: Option<String>,
    pub ultima_atualizacao: Option<String>,
}

impl SourceHealthMetrics {
    fn nova(fonte_id: &str) -> Self {
        Self {
            fonte_id: fonte_id.to_string(),
            estado: SourceHealthStatus::Operacional,
            total_requisicoes: 0,
            total_sucessos: 0,
            total_falhas: 0,
            falhas_consecutivas: 0,
            latencia_media_ms: 0,
            ultima_latencia_ms: 0,
            mudancas_estruturais_detectadas: 0,
            ultimo_erro: None,
            ultima_atualizacao: None,
        }
    }
}

/// Monitor passivo de saúde de fontes.
#[derive(Debug, Default)]
pub struct SourceHealthMonitor {
    metricas: RwLock<HashMap<String, SourceHealthMetrics>>,
}

static GLOBAL_MONITOR: OnceLock<SourceHealthMonitor> = OnceLock::new();

impl SourceHealthMonitor {
    pub fn novo() -> Self {
        Self {
            metricas: RwLock::new(HashMap::new()),
        }
    }

    /// Instância global compartilhada para coleta passiva em requisições reais.
    pub fn global() -> &'static Self {
        GLOBAL_MONITOR.get_or_init(Self::novo)
    }

    /// Registra o sucesso de uma requisição real e atualiza latência média.
    pub fn registrar_sucesso(&self, fonte_id: &str, latencia_ms: u64) {
        let Ok(mut mapa) = self.metricas.write() else {
            return;
        };
        let entry = mapa
            .entry(fonte_id.to_string())
            .or_insert_with(|| SourceHealthMetrics::nova(fonte_id));
        entry.total_requisicoes += 1;
        entry.total_sucessos += 1;
        entry.falhas_consecutivas = 0;
        entry.ultima_latencia_ms = latencia_ms;
        let n = entry.total_requisicoes;
        entry.latencia_media_ms =
            ((entry.latencia_media_ms * (n - 1)) + latencia_ms) / n.max(1);
        entry.estado = if latencia_ms > 5_000 {
            SourceHealthStatus::Degradada
        } else {
            SourceHealthStatus::Operacional
        };
        entry.ultima_atualizacao = Some(Utc::now().to_rfc3339());
    }

    /// Registra falha de uma requisição real (e opcionalmente mudança estrutural no HTML/API).
    pub fn registrar_falha(
        &self,
        fonte_id: &str,
        latencia_ms: u64,
        erro: &str,
        mudanca_estrutural: bool,
    ) {
        let Ok(mut mapa) = self.metricas.write() else {
            return;
        };
        let entry = mapa
            .entry(fonte_id.to_string())
            .or_insert_with(|| SourceHealthMetrics::nova(fonte_id));
        entry.total_requisicoes += 1;
        entry.total_falhas += 1;
        entry.falhas_consecutivas += 1;
        entry.ultima_latencia_ms = latencia_ms;
        let n = entry.total_requisicoes;
        entry.latencia_media_ms =
            ((entry.latencia_media_ms * (n - 1)) + latencia_ms) / n.max(1);
        if mudanca_estrutural {
            entry.mudancas_estruturais_detectadas += 1;
        }
        entry.ultimo_erro = Some(erro.to_string());
        entry.estado = if entry.falhas_consecutivas >= 3 {
            SourceHealthStatus::Indisponivel
        } else {
            SourceHealthStatus::Degradada
        };
        entry.ultima_atualizacao = Some(Utc::now().to_rfc3339());
    }

    /// Registra mudança estrutural detectada durante parsing/extração real.
    pub fn registrar_mudanca_estrutural(&self, fonte_id: &str, detalhe: &str) {
        let Ok(mut mapa) = self.metricas.write() else {
            return;
        };
        let entry = mapa
            .entry(fonte_id.to_string())
            .or_insert_with(|| SourceHealthMetrics::nova(fonte_id));
        entry.mudancas_estruturais_detectadas += 1;
        entry.ultimo_erro = Some(detalhe.to_string());
        if entry.estado == SourceHealthStatus::Operacional {
            entry.estado = SourceHealthStatus::Degradada;
        }
        entry.ultima_atualizacao = Some(Utc::now().to_rfc3339());
    }

    pub fn obter(&self, fonte_id: &str) -> Option<SourceHealthMetrics> {
        let mapa = self.metricas.read().ok()?;
        mapa.get(fonte_id).cloned()
    }

    pub fn listar_todos(&self) -> Vec<SourceHealthMetrics> {
        let Ok(mapa) = self.metricas.read() else {
            return Vec::new();
        };
        let mut lista: Vec<_> = mapa.values().cloned().collect();
        lista.sort_by(|a, b| a.fonte_id.cmp(&b.fonte_id));
        lista
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coleta_passiva_atualiza_latencia_degradacao_e_recuperacao() {
        let mon = SourceHealthMonitor::novo();

        mon.registrar_sucesso("mangadex", 120);
        mon.registrar_sucesso("mangadex", 280);
        let m = mon.obter("mangadex").unwrap();
        assert_eq!(m.estado, SourceHealthStatus::Operacional);
        assert_eq!(m.total_requisicoes, 2);
        assert_eq!(m.latencia_media_ms, 200);

        mon.registrar_falha("mangadex", 500, "mudanca de seletor HTML", true);
        let m2 = mon.obter("mangadex").unwrap();
        assert_eq!(m2.estado, SourceHealthStatus::Degradada);
        assert_eq!(m2.mudancas_estruturais_detectadas, 1);

        mon.registrar_falha("mangadex", 800, "timeout", false);
        mon.registrar_falha("mangadex", 800, "timeout", false);
        assert_eq!(
            mon.obter("mangadex").unwrap().estado,
            SourceHealthStatus::Indisponivel
        );

        // Recupera automaticamente quando uma requisição real volta a ter sucesso
        mon.registrar_sucesso("mangadex", 150);
        assert_eq!(
            mon.obter("mangadex").unwrap().estado,
            SourceHealthStatus::Operacional
        );
    }
}
