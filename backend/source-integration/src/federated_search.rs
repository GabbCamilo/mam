//! Motor de Pesquisa Federada (`FederatedSearchEngine`) para a Global Discovery Network.
//!
//! Coordena consultas paralelas controladas por semáforo entre múltiplas fontes
//! validadas (`trait Fonte` e conectores declarativos), aplicando timeout, retry
//! com backoff exponencial em falhas transitórias e isolamento de falhas parciais.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

use crate::api_executor;
use crate::connectors::ConectorSiteConfig;
use crate::fonte::{Fonte, FonteError};
use crate::registry::{MetadataRecord, SourceRegistry};

/// Parâmetros de consulta federada (por título, alternativo, autor ou ID externo).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FederatedQuery {
    pub consulta: String,
    #[serde(default)]
    pub titulos_alternativos: Vec<String>,
    pub autor: Option<String>,
    pub identificador_externo: Option<String>,
    #[serde(default)]
    pub fontes_filtradas: Vec<String>,
    pub max_concorrencia: usize,
    pub timeout_ms: u64,
    pub max_retries: usize,
    #[serde(default)]
    pub incluir_web_cdp: bool,
}

impl FederatedQuery {
    pub fn nova(consulta: impl Into<String>) -> Self {
        Self {
            consulta: consulta.into(),
            titulos_alternativos: Vec::new(),
            autor: None,
            identificador_externo: None,
            fontes_filtradas: Vec::new(),
            max_concorrencia: 4,
            timeout_ms: 8_000,
            max_retries: 1,
            incluir_web_cdp: false,
        }
    }

    /// Termos efetivos de consulta (principal + alternativos + autor/ID quando aplicável).
    pub fn termos_busca(&self) -> Vec<String> {
        let mut out = Vec::new();
        for cand in std::iter::once(self.consulta.as_str())
            .chain(self.titulos_alternativos.iter().map(String::as_str))
            .chain(self.autor.as_deref())
            .chain(self.identificador_externo.as_deref())
        {
            let t = cand.trim();
            if !t.is_empty() && !out.iter().any(|x: &String| x.eq_ignore_ascii_case(t)) {
                out.push(t.to_string());
            }
        }
        out
    }
}

/// Resultado normalizado retornado por uma fonte na pesquisa federada.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FederatedSourceResult {
    pub fonte_id: String,
    pub fonte_nome: String,
    pub metadados: MetadataRecord,
    pub confianca: f32,
}

/// Falha isolada de uma fonte durante a consulta federada.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FederatedSourceError {
    pub fonte_id: String,
    pub motivo: String,
    pub transitoria: bool,
    pub tentativas: usize,
}

/// Relatório consolidado da pesquisa federada (resultados válidos + falhas isoladas).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FederatedSearchReport {
    pub consulta: String,
    pub resultados: Vec<FederatedSourceResult>,
    pub falhas: Vec<FederatedSourceError>,
    pub fontes_consultadas: usize,
    pub duracao_ms: u64,
}

pub struct FederatedSearchEngine;

impl FederatedSearchEngine {
    /// Executa busca federada paralela controlada entre fontes programáticas (`Fonte`)
    /// e conectores declarativos com `api_busca` aprovados no `SourceRegistry`.
    pub async fn pesquisar(
        query: &FederatedQuery,
        registry: &SourceRegistry,
        fontes_programaticas: &[Arc<dyn Fonte>],
        conectores_api: &[ConectorSiteConfig],
    ) -> FederatedSearchReport {
        let inicio = Instant::now();
        let termos = query.termos_busca();
        if termos.is_empty() {
            return FederatedSearchReport {
                consulta: query.consulta.clone(),
                resultados: Vec::new(),
                falhas: Vec::new(),
                fontes_consultadas: 0,
                duracao_ms: 0,
            };
        }

        let consulta_principal = termos[0].clone();
        let semaforo = Arc::new(Semaphore::new(query.max_concorrencia.max(1)));
        let timeout_dur = Duration::from_millis(query.timeout_ms.max(200));
        let filtro_set: HashSet<String> = query
            .fontes_filtradas
            .iter()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        let aptas: HashSet<String> = registry
            .fontes_aptas_para_pesquisa()
            .into_iter()
            .map(|c| c.id.to_lowercase())
            .collect();

        let mut handles = Vec::new();
        let mut fontes_consultadas = 0usize;

        for fonte in fontes_programaticas {
            let fid = fonte.id().to_lowercase();
            if !fonte.eh_autorizada() || !aptas.contains(&fid) {
                continue;
            }
            if !filtro_set.is_empty() && !filtro_set.contains(&fid) {
                continue;
            }
            fontes_consultadas += 1;
            let f_clone = Arc::clone(fonte);
            let sem_clone = Arc::clone(&semaforo);
            let termo = consulta_principal.clone();
            let retries = query.max_retries;

            handles.push(tokio::spawn(async move {
                executar_fonte_com_retry(f_clone, &termo, sem_clone, timeout_dur, retries).await
            }));
        }

        // Ordena conectores priorizando fontes operacionais (e evitando indisponíveis no início)
        let mut conectores_ordenados: Vec<&ConectorSiteConfig> = conectores_api.iter().collect();
        let saude_map: std::collections::HashMap<String, crate::health_monitor::SourceHealthStatus> =
            crate::health_monitor::SourceHealthMonitor::global()
                .listar_todos()
                .into_iter()
                .map(|m| (m.fonte_id.to_lowercase(), m.estado))
                .collect();
        conectores_ordenados.sort_by_key(|c| {
            match saude_map.get(&c.id.to_lowercase()) {
                Some(crate::health_monitor::SourceHealthStatus::Operacional) => 0,
                None => 1,
                Some(crate::health_monitor::SourceHealthStatus::Degradada) => 2,
                Some(crate::health_monitor::SourceHealthStatus::Indisponivel) => 3,
            }
        });

        for cfg in conectores_ordenados {
            let cid = cfg.id.to_lowercase();
            if !aptas.contains(&cid) {
                continue;
            }
            if !filtro_set.is_empty() && !filtro_set.contains(&cid) {
                continue;
            }
            if cfg.api_busca.is_some() {
                fontes_consultadas += 1;
                let cfg_clone = cfg.clone();
                let sem_clone = Arc::clone(&semaforo);
                let termo = consulta_principal.clone();
                let retries = query.max_retries;

                handles.push(tokio::spawn(async move {
                    executar_api_conector_com_retry(cfg_clone, &termo, sem_clone, timeout_dur, retries)
                        .await
                }));
            } else if query.incluir_web_cdp && cfg.url_busca.is_some() {
                fontes_consultadas += 1;
                let cfg_clone = cfg.clone();
                let sem_clone = Arc::clone(&semaforo);
                let termo = consulta_principal.clone();
                handles.push(tokio::spawn(async move {
                    executar_web_cdp_conector(cfg_clone, &termo, sem_clone).await
                }));
            }
        }

        let mut resultados = Vec::new();
        let mut falhas = Vec::new();
        let mut vistos = HashSet::new();

        for h in handles {
            match h.await {
                Ok(Ok(mut itens)) => {
                    for item in itens.drain(..) {
                        let chave = item
                            .metadados
                            .identificadores_externos
                            .first()
                            .map(|id| format!("{}:{}", id.fonte_id, id.id_externo))
                            .unwrap_or_else(|| {
                                format!("{}:{}", item.fonte_id, item.metadados.titulo_principal)
                            });
                        if vistos.insert(chave) {
                            resultados.push(item);
                        }
                    }
                }
                Ok(Err(err)) => falhas.push(err),
                Err(join_err) => falhas.push(FederatedSourceError {
                    fonte_id: "desconhecida".to_string(),
                    motivo: format!("Falha interna de tarefa: {}", join_err),
                    transitoria: false,
                    tentativas: 1,
                }),
            }
        }

        FederatedSearchReport {
            consulta: query.consulta.clone(),
            resultados,
            falhas,
            fontes_consultadas,
            duracao_ms: inicio.elapsed().as_millis() as u64,
        }
    }
}

async fn executar_fonte_com_retry(
    fonte: Arc<dyn Fonte>,
    termo: &str,
    semaforo: Arc<Semaphore>,
    timeout_dur: Duration,
    max_retries: usize,
) -> Result<Vec<FederatedSourceResult>, FederatedSourceError> {
    let _permit = semaforo.acquire().await.map_err(|_| FederatedSourceError {
        fonte_id: fonte.id().to_string(),
        motivo: "Semáforo encerrado".to_string(),
        transitoria: false,
        tentativas: 0,
    })?;

    let mut tentativas = 0usize;
    loop {
        tentativas += 1;
        let inicio_req = Instant::now();
        let res = tokio::time::timeout(timeout_dur, fonte.buscar_obras(termo)).await;
        let lat_ms = inicio_req.elapsed().as_millis() as u64;
        match res {
            Ok(Ok(obras)) => {
                crate::health_monitor::SourceHealthMonitor::global()
                    .registrar_sucesso(fonte.id(), lat_ms);
                return Ok(obras
                    .into_iter()
                    .map(|o| FederatedSourceResult {
                        fonte_id: fonte.id().to_string(),
                        fonte_nome: fonte.nome().to_string(),
                        metadados: MetadataRecord::from_obra_encontrada(fonte.id(), &o),
                        confianca: 0.9,
                    })
                    .collect());
            }
            Ok(Err(err)) => {
                let transitoria = matches!(err, FonteError::Rede(_));
                if transitoria && tentativas <= max_retries {
                    let backoff = Duration::from_millis(60 * (1u64 << (tentativas - 1).min(4)));
                    tokio::time::sleep(backoff).await;
                    continue;
                }
                crate::health_monitor::SourceHealthMonitor::global().registrar_falha(
                    fonte.id(),
                    lat_ms,
                    &err.to_string(),
                    false,
                );
                return Err(FederatedSourceError {
                    fonte_id: fonte.id().to_string(),
                    motivo: err.to_string(),
                    transitoria,
                    tentativas,
                });
            }
            Err(_) => {
                if tentativas <= max_retries {
                    let backoff = Duration::from_millis(60 * (1u64 << (tentativas - 1).min(4)));
                    tokio::time::sleep(backoff).await;
                    continue;
                }
                let msg = format!("Timeout após {} ms", timeout_dur.as_millis());
                crate::health_monitor::SourceHealthMonitor::global().registrar_falha(
                    fonte.id(),
                    lat_ms,
                    &msg,
                    false,
                );
                return Err(FederatedSourceError {
                    fonte_id: fonte.id().to_string(),
                    motivo: msg,
                    transitoria: true,
                    tentativas,
                });
            }
        }
    }
}

async fn executar_web_cdp_conector(
    cfg: ConectorSiteConfig,
    termo: &str,
    semaforo: Arc<Semaphore>,
) -> Result<Vec<FederatedSourceResult>, FederatedSourceError> {
    let _permit = semaforo.acquire().await.map_err(|_| FederatedSourceError {
        fonte_id: cfg.id.clone(),
        motivo: "Semáforo encerrado".to_string(),
        transitoria: false,
        tentativas: 0,
    })?;
    if cfg
        .url_busca
        .as_deref()
        .is_some_and(|u| u.contains(".example") || u.contains("127.0.0.1") || u.contains("localhost"))
    {
        return Ok(Vec::new());
    }
    let inicio_req = Instant::now();
    let res = tokio::time::timeout(
        Duration::from_secs(25),
        crate::connectors::GerenciadorConectores::buscar_obras_via_cdp(&cfg, termo),
    )
    .await;
    let lat_ms = inicio_req.elapsed().as_millis() as u64;
    match res {
        Ok(Ok(obras)) => {
            crate::health_monitor::SourceHealthMonitor::global()
                .registrar_sucesso(&cfg.id, lat_ms);
            let tokens: Vec<String> = termo
                .split(|c: char| !c.is_alphanumeric())
                .map(|t| t.trim().to_lowercase())
                .filter(|t| t.len() >= 2)
                .collect();
            Ok(obras
                .into_iter()
                .filter(|o| {
                    if tokens.is_empty() {
                        return true;
                    }
                    let t_low = o.titulo.to_lowercase();
                    tokens.iter().any(|tok| t_low.contains(tok))
                })
                .map(|o| FederatedSourceResult {
                    fonte_id: cfg.id.clone(),
                    fonte_nome: cfg.nome.clone(),
                    metadados: MetadataRecord::from_obra_encontrada(
                        &cfg.id,
                        &crate::fonte::ObraEncontrada {
                            obra_id_fonte: o.obra_id_fonte,
                            titulo: o.titulo,
                            autor: o.autor,
                            descricao: o.descricao,
                            capa_url: o.capa_url,
                        },
                    ),
                    confianca: 0.8,
                })
                .collect())
        }
        Ok(Err(err)) => {
            crate::health_monitor::SourceHealthMonitor::global().registrar_falha(
                &cfg.id,
                lat_ms,
                &err.to_string(),
                false,
            );
            Err(FederatedSourceError {
                fonte_id: cfg.id,
                motivo: err.to_string(),
                transitoria: false,
                tentativas: 1,
            })
        }
        Err(_) => {
            let msg = "Timeout CDP após 25s".to_string();
            crate::health_monitor::SourceHealthMonitor::global()
                .registrar_falha(&cfg.id, lat_ms, &msg, false);
            Err(FederatedSourceError {
                fonte_id: cfg.id,
                motivo: msg,
                transitoria: true,
                tentativas: 1,
            })
        }
    }
}

async fn executar_api_conector_com_retry(
    cfg: ConectorSiteConfig,
    termo: &str,
    semaforo: Arc<Semaphore>,
    timeout_dur: Duration,
    max_retries: usize,
) -> Result<Vec<FederatedSourceResult>, FederatedSourceError> {
    let _permit = semaforo.acquire().await.map_err(|_| FederatedSourceError {
        fonte_id: cfg.id.clone(),
        motivo: "Semáforo encerrado".to_string(),
        transitoria: false,
        tentativas: 0,
    })?;
    let Some(api_cfg) = cfg.api_busca.clone() else {
        return Ok(Vec::new());
    };

    let mut tentativas = 0usize;
    loop {
        tentativas += 1;
        let inicio_req = Instant::now();
        let res = tokio::time::timeout(
            timeout_dur,
            api_executor::ExecutorApiConector::buscar(&cfg.id, &api_cfg, termo),
        )
        .await;
        let lat_ms = inicio_req.elapsed().as_millis() as u64;
        match res {
            Ok(Ok(obras)) => {
                crate::health_monitor::SourceHealthMonitor::global()
                    .registrar_sucesso(&cfg.id, lat_ms);
                return Ok(obras
                    .into_iter()
                    .map(|o| FederatedSourceResult {
                        fonte_id: cfg.id.clone(),
                        fonte_nome: cfg.nome.clone(),
                        metadados: MetadataRecord::from_obra_encontrada(
                            &cfg.id,
                            &crate::fonte::ObraEncontrada {
                                obra_id_fonte: o.obra_id_fonte,
                                titulo: o.titulo,
                                autor: None,
                                descricao: None,
                                capa_url: o.capa_url,
                            },
                        ),
                        confianca: 0.8,
                    })
                    .collect());
            }
            Ok(Err(err)) => {
                if tentativas <= max_retries {
                    let backoff = Duration::from_millis(60 * (1u64 << (tentativas - 1).min(4)));
                    tokio::time::sleep(backoff).await;
                    continue;
                }
                return Err(FederatedSourceError {
                    fonte_id: cfg.id.clone(),
                    motivo: err.to_string(),
                    transitoria: true,
                    tentativas,
                });
            }
            Err(_) => {
                if tentativas <= max_retries {
                    let backoff = Duration::from_millis(60 * (1u64 << (tentativas - 1).min(4)));
                    tokio::time::sleep(backoff).await;
                    continue;
                }
                return Err(FederatedSourceError {
                    fonte_id: cfg.id.clone(),
                    motivo: format!("Timeout após {} ms", timeout_dur.as_millis()),
                    transitoria: true,
                    tentativas,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct FonteSucessoMock {
        id: &'static str,
        titulo: &'static str,
    }

    #[async_trait]
    impl Fonte for FonteSucessoMock {
        fn id(&self) -> &str {
            self.id
        }
        fn nome(&self) -> &str {
            self.id
        }
        fn eh_autorizada(&self) -> bool {
            true
        }
        async fn buscar_obras(&self, _c: &str) -> Result<Vec<crate::fonte::ObraEncontrada>, FonteError> {
            Ok(vec![crate::fonte::ObraEncontrada {
                obra_id_fonte: format!("{}-001", self.id),
                titulo: self.titulo.to_string(),
                autor: Some("Autor Teste".to_string()),
                descricao: None,
                capa_url: None,
            }])
        }
        async fn listar_capitulos(&self, _o: &str) -> Result<Vec<crate::fonte::CapituloEncontrado>, FonteError> {
            Ok(Vec::new())
        }
        async fn obter_capitulo(&self, _c: &str) -> Result<Vec<u8>, FonteError> {
            Ok(Vec::new())
        }
    }

    struct FonteTimeoutMock;

    #[async_trait]
    impl Fonte for FonteTimeoutMock {
        fn id(&self) -> &str {
            "fonte-lenta"
        }
        fn nome(&self) -> &str {
            "Fonte Lenta"
        }
        fn eh_autorizada(&self) -> bool {
            true
        }
        async fn buscar_obras(&self, _c: &str) -> Result<Vec<crate::fonte::ObraEncontrada>, FonteError> {
            tokio::time::sleep(Duration::from_millis(800)).await;
            Ok(Vec::new())
        }
        async fn listar_capitulos(&self, _o: &str) -> Result<Vec<crate::fonte::CapituloEncontrado>, FonteError> {
            Ok(Vec::new())
        }
        async fn obter_capitulo(&self, _c: &str) -> Result<Vec<u8>, FonteError> {
            Ok(Vec::new())
        }
    }

    struct FonteRetryMock {
        tentativas: AtomicUsize,
    }

    #[async_trait]
    impl Fonte for FonteRetryMock {
        fn id(&self) -> &str {
            "fonte-retry"
        }
        fn nome(&self) -> &str {
            "Fonte Retry"
        }
        fn eh_autorizada(&self) -> bool {
            true
        }
        async fn buscar_obras(&self, _c: &str) -> Result<Vec<crate::fonte::ObraEncontrada>, FonteError> {
            let n = self.tentativas.fetch_add(1, Ordering::SeqCst);
            if n == 0 {
                return Err(FonteError::Rede("erro transitorio".to_string()));
            }
            Ok(vec![crate::fonte::ObraEncontrada {
                obra_id_fonte: "retry-1".to_string(),
                titulo: "Obra Recuperada".to_string(),
                autor: None,
                descricao: None,
                capa_url: None,
            }])
        }
        async fn listar_capitulos(&self, _o: &str) -> Result<Vec<crate::fonte::CapituloEncontrado>, FonteError> {
            Ok(Vec::new())
        }
        async fn obter_capitulo(&self, _c: &str) -> Result<Vec<u8>, FonteError> {
            Ok(Vec::new())
        }
    }

    #[tokio::test]
    async fn pesquisa_federada_isola_timeout_aplica_retry_e_preserva_resultados() {
        let mut reg = SourceRegistry::novo();
        for id in ["mangadex", "fonte-lenta", "fonte-retry"] {
            let mut c = SourceRegistry::contrato_mangadex_padrao();
            c.id = id.to_string();
            c.nome = id.to_string();
            reg.registrar_contrato(c).unwrap();
        }
        // Candidata não registrada como Validada não deve ser consultada
        reg.registrar_candidata("candidata-x", "Candidata X", "x.invalid")
            .unwrap();

        let fontes: Vec<Arc<dyn Fonte>> = vec![
            Arc::new(FonteSucessoMock {
                id: "mangadex",
                titulo: "Medaka Box",
            }),
            Arc::new(FonteTimeoutMock),
            Arc::new(FonteRetryMock {
                tentativas: AtomicUsize::new(0),
            }),
            Arc::new(FonteSucessoMock {
                id: "candidata-x",
                titulo: "Nao Deve Aparecer",
            }),
        ];

        let mut query = FederatedQuery::nova("Medaka Box");
        query.timeout_ms = 220;
        query.max_retries = 1;
        query.max_concorrencia = 2;

        let report = FederatedSearchEngine::pesquisar(&query, &reg, &fontes, &[]).await;
        assert_eq!(report.fontes_consultadas, 3);
        assert_eq!(report.resultados.len(), 2);
        assert_eq!(report.falhas.len(), 1);
        assert_eq!(report.falhas[0].fonte_id, "fonte-lenta");
        assert!(report.falhas[0].transitoria);
        assert_eq!(report.falhas[0].tentativas, 2);
        assert!(report
            .resultados
            .iter()
            .any(|r| r.fonte_id == "mangadex" && r.metadados.titulo_principal == "Medaka Box"));
        assert!(report
            .resultados
            .iter()
            .any(|r| r.fonte_id == "fonte-retry" && r.metadados.titulo_principal == "Obra Recuperada"));
    }
}
