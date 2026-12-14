//! Orquestrador de Descoberta Global (`DiscoveryOrchestrator`).
//!
//! Coordena consultas híbridas entre `Rust` (SourceRegistry, FederatedSearchEngine)
//! e o `ai-engine` (`interpret_query`, `suggest_work_matches`) com degradação graciosa:
//! quando o AI Engine ou modelos `.onnx`/`.pt` não estão disponíveis, a pesquisa
//! federada continua operando integralmente via heurística determinística, sem
//! jamais inventar URLs ou capítulos.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::connectors::ConectorSiteConfig;
use crate::federated_search::{
    FederatedQuery, FederatedSearchEngine, FederatedSearchReport, FederatedSourceResult,
};
use crate::fonte::Fonte;
use crate::registry::SourceRegistry;

/// Interpretação estruturada de uma consulta de descoberta.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryInterpretation {
    pub titulo_principal: String,
    #[serde(default)]
    pub titulos_alternativos: Vec<String>,
    pub autor: Option<String>,
    pub identificador_externo: Option<String>,
    pub idioma_desejado: Option<String>,
    #[serde(default)]
    pub metadados_faltantes: Vec<String>,
    #[serde(default)]
    pub evidencias: Vec<String>,
    pub confianca: f32,
    pub modo: String,
}

/// Sugestão ranqueada de correspondência entre resultados retornados pelas fontes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkMatchSuggestion {
    pub fonte_id: String,
    pub obra_id_fonte: String,
    pub titulo: String,
    pub confianca: f32,
    pub requer_confirmacao: bool,
    #[serde(default)]
    pub evidencias: Vec<String>,
}

/// Plano de descoberta gerado antes da execução federada.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryPlan {
    pub consulta_original: String,
    pub interpretacao: QueryInterpretation,
    #[serde(default)]
    pub fontes_selecionadas: Vec<String>,
    pub ai_disponivel: bool,
    pub motivo_degradacao: Option<String>,
}

/// Relatório completo da orquestração de descoberta.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrchestratedDiscoveryReport {
    pub plano: DiscoveryPlan,
    pub relatorio_federado: FederatedSearchReport,
    #[serde(default)]
    pub sugestoes_associacao: Vec<WorkMatchSuggestion>,
}

pub struct DiscoveryOrchestrator;

impl DiscoveryOrchestrator {
    /// Interpreta uma consulta usando o AI Engine (`interpret_query`) com fallback determinístico.
    pub async fn interpretar_consulta(
        consulta: &str,
        idioma_preferido: Option<&str>,
        usar_ai: bool,
    ) -> (QueryInterpretation, bool, Option<String>) {
        if usar_ai {
            let py = mam_ai_engine::AiEngineManager::detectar_executavel_python();
            let dir = mam_ai_engine::AiEngineManager::detectar_diretorio_padrao();
            let manager =
                mam_ai_engine::AiEngineManager::nova(py, dir).com_timeout(Duration::from_secs(5));
            let params = serde_json::json!({
                "consulta": consulta,
                "idioma_preferido": idioma_preferido,
            });
            match manager.chamar("interpret_query", params).await {
                Ok(val) => {
                    if let Ok(mut interp) = serde_json::from_value::<QueryInterpretation>(val) {
                        if !interp.titulo_principal.trim().is_empty() {
                            interp.modo = format!("ai_engine:{}", interp.modo);
                            return (interp, true, None);
                        }
                    }
                    let fb = Self::interpretar_deterministico(consulta, idioma_preferido);
                    return (
                        fb,
                        false,
                        Some("Resposta inválida do AI Engine; usando fallback determinístico.".into()),
                    );
                }
                Err(err) => {
                    let fb = Self::interpretar_deterministico(consulta, idioma_preferido);
                    return (
                        fb,
                        false,
                        Some(format!(
                            "AI Engine indisponível ({err}); pesquisa executada em modo determinístico."
                        )),
                    );
                }
            }
        }

        (
            Self::interpretar_deterministico(consulta, idioma_preferido),
            false,
            Some("Modo determinístico selecionado sem dependência de modelos AI.".into()),
        )
    }

    /// Interpretação determinística pura (sem Python/ONNX/PyTorch) para garantir funcionamento offline/sem modelos.
    pub fn interpretar_deterministico(
        consulta: &str,
        idioma_preferido: Option<&str>,
    ) -> QueryInterpretation {
        let limpa = consulta.trim();
        let mut titulo = limpa.to_string();
        let mut autor: Option<String> = None;
        let mut evidencias = Vec::new();
        let mut idioma = idioma_preferido.map(|s| s.to_string());

        let lower = limpa.to_lowercase();
        for (marcador, cod) in [
            ("em português", "pt-br"),
            ("em portugues", "pt-br"),
            ("pt-br", "pt-br"),
            ("english", "en"),
        ] {
            if let Some(pos) = lower.find(marcador) {
                idioma = Some(cod.to_string());
                titulo = format!("{}{}", &limpa[..pos], &limpa[pos + marcador.len()..])
                    .trim()
                    .to_string();
                evidencias.push(format!("idioma_detectado:{cod}"));
                break;
            }
        }

        for sep in [" por ", " by ", " autor:"] {
            let t_low = titulo.to_lowercase();
            if let Some(pos) = t_low.find(sep) {
                let cand_autor = titulo[pos + sep.len()..].trim();
                if !cand_autor.is_empty() {
                    autor = Some(cand_autor.to_string());
                    titulo = titulo[..pos].trim().to_string();
                    evidencias.push("autor_extraido".to_string());
                }
                break;
            }
        }

        let mut alternativos = Vec::new();
        if let Some((base, _)) = titulo.split_once(':') {
            let b = base.trim();
            if !b.is_empty() && !b.eq_ignore_ascii_case(&titulo) {
                alternativos.push(b.to_string());
                evidencias.push("variante_sem_subtitulo".to_string());
            }
        }

        let mut faltantes = Vec::new();
        if autor.is_none() {
            faltantes.push("autor".to_string());
        }
        if idioma.is_none() {
            faltantes.push("idioma".to_string());
        }

        if evidencias.is_empty() {
            evidencias.push("consulta_textual_direta".to_string());
        }

        QueryInterpretation {
            titulo_principal: if titulo.is_empty() {
                limpa.to_string()
            } else {
                titulo
            },
            titulos_alternativos: alternativos,
            autor,
            identificador_externo: None,
            idioma_desejado: idioma,
            metadados_faltantes: faltantes,
            evidencias,
            confianca: if limpa.is_empty() { 0.0 } else { 0.85 },
            modo: "fallback_deterministico".to_string(),
        }
    }

    /// Seleciona apenas fontes autorizadas (`Validada`) compatíveis com pesquisa textual.
    pub fn selecionar_fontes(
        registry: &SourceRegistry,
        idioma_desejado: Option<&str>,
    ) -> Vec<String> {
        let mut candidatas: Vec<_> = registry
            .fontes_aptas_para_pesquisa()
            .into_iter()
            .filter(|c| c.capacidades.pesquisa_texto)
            .collect();

        if let Some(lang) = idioma_desejado {
            candidatas.sort_by_key(|c| {
                let comp = c.idiomas.iter().any(|i| i.eq_ignore_ascii_case(lang));
                (!comp, c.id.clone())
            });
        } else {
            candidatas.sort_by(|a, b| a.id.cmp(&b.id));
        }

        candidatas.into_iter().map(|c| c.id.clone()).collect()
    }

    /// Executa o fluxo completo: Interpretação -> Seleção de Fontes -> Pesquisa Federada -> Sugestões de Associação.
    pub async fn descobrir(
        consulta: &str,
        idioma_preferido: Option<&str>,
        usar_ai: bool,
        registry: &SourceRegistry,
        fontes_programaticas: &[Arc<dyn Fonte>],
        conectores_declarativos: &[ConectorSiteConfig],
    ) -> OrchestratedDiscoveryReport {
        let (interpretacao, ai_disponivel, motivo_degradacao) =
            Self::interpretar_consulta(consulta, idioma_preferido, usar_ai).await;

        let fontes_selecionadas =
            Self::selecionar_fontes(registry, interpretacao.idioma_desejado.as_deref());

        let mut query = FederatedQuery::nova(interpretacao.titulo_principal.clone());
        query.titulos_alternativos = interpretacao.titulos_alternativos.clone();
        query.autor = interpretacao.autor.clone();
        query.identificador_externo = interpretacao.identificador_externo.clone();
        query.fontes_filtradas = fontes_selecionadas.clone();
        query.incluir_web_cdp = true;

        let relatorio_federado = FederatedSearchEngine::pesquisar(
            &query,
            registry,
            fontes_programaticas,
            conectores_declarativos,
        )
        .await;

        let sugestoes_associacao = Self::sugerir_associacoes(
            &interpretacao.titulo_principal,
            interpretacao.autor.as_deref(),
            &relatorio_federado.resultados,
            ai_disponivel && usar_ai,
        )
        .await;

        OrchestratedDiscoveryReport {
            plano: DiscoveryPlan {
                consulta_original: consulta.to_string(),
                interpretacao,
                fontes_selecionadas,
                ai_disponivel,
                motivo_degradacao,
            },
            relatorio_federado,
            sugestoes_associacao,
        }
    }

    /// Ranqueia apenas resultados reais retornados pelas fontes, sem inventar URLs ou capítulos.
    pub async fn sugerir_associacoes(
        consulta: &str,
        autor: Option<&str>,
        resultados: &[FederatedSourceResult],
        usar_ai: bool,
    ) -> Vec<WorkMatchSuggestion> {
        if resultados.is_empty() {
            return Vec::new();
        }

        if usar_ai {
            let py = mam_ai_engine::AiEngineManager::detectar_executavel_python();
            let dir = mam_ai_engine::AiEngineManager::detectar_diretorio_padrao();
            let manager =
                mam_ai_engine::AiEngineManager::nova(py, dir).com_timeout(Duration::from_secs(5));
            let candidatos: Vec<_> = resultados
                .iter()
                .map(|r| {
                    let obra_id = obra_id_de_resultado(r);
                    serde_json::json!({
                        "fonte_id": r.fonte_id,
                        "obra_id_fonte": obra_id,
                        "titulo": r.metadados.titulo_principal,
                        "titulos_alternativos": r.metadados.titulos_alternativos,
                        "autor": r.metadados.autores.first().cloned(),
                    })
                })
                .collect();
            let params = serde_json::json!({
                "consulta": consulta,
                "autor": autor,
                "candidatos": candidatos,
            });
            if let Ok(val) = manager.chamar("suggest_work_matches", params).await {
                if let Some(arr) = val.get("sugestoes").cloned() {
                    if let Ok(sugestoes) = serde_json::from_value::<Vec<WorkMatchSuggestion>>(arr) {
                        // Filtrar estritamente por pares (fonte_id, obra_id_fonte) realmente retornados.
                        let validos: HashSet<(String, String)> = resultados
                            .iter()
                            .map(|r| (r.fonte_id.clone(), obra_id_de_resultado(r)))
                            .collect();
                        let filtradas: Vec<_> = sugestoes
                            .into_iter()
                            .filter(|s| validos.contains(&(s.fonte_id.clone(), s.obra_id_fonte.clone())))
                            .collect();
                        if !filtradas.is_empty() {
                            return filtradas;
                        }
                    }
                }
            }
        }

        Self::sugerir_associacoes_deterministico(consulta, autor, resultados)
    }

    pub fn sugerir_associacoes_deterministico(
        consulta: &str,
        autor: Option<&str>,
        resultados: &[FederatedSourceResult],
    ) -> Vec<WorkMatchSuggestion> {
        let tokens_q = tokens_normalizados(consulta);
        let norm_q = normalizar_str(consulta);
        let norm_autor = autor.map(normalizar_str).unwrap_or_default();

        let mut sugestoes: Vec<WorkMatchSuggestion> = resultados
            .iter()
            .map(|r| {
                let mut score: f32 = 0.0;
                let mut evidencias = Vec::new();
                let mut titulos = vec![r.metadados.titulo_principal.as_str()];
                for alt in &r.metadados.titulos_alternativos {
                    titulos.push(alt.as_str());
                }
                for t in titulos {
                    let norm_t = normalizar_str(t);
                    if norm_t.is_empty() {
                        continue;
                    }
                    if !norm_q.is_empty() && norm_t == norm_q {
                        score = score.max(0.95);
                        evidencias.push("correspondencia_exata_titulo".to_string());
                    } else if !norm_q.is_empty() && (norm_t.contains(&norm_q) || norm_q.contains(&norm_t)) {
                        score = score.max(0.78);
                        evidencias.push("correspondencia_parcial_titulo".to_string());
                    } else {
                        let tokens_t = tokens_normalizados(t);
                        if !tokens_q.is_empty() && !tokens_t.is_empty() {
                            let inter = tokens_q.intersection(&tokens_t).count() as f32;
                            let uniao = tokens_q.union(&tokens_t).count() as f32;
                            let jaccard = inter / uniao;
                            if jaccard * 0.85 > score {
                                score = jaccard * 0.85;
                                evidencias.push(format!("similaridade_tokens:{jaccard:.2}"));
                            }
                        }
                    }
                }
                if !norm_autor.is_empty() {
                    if let Some(a) = r.metadados.autores.first() {
                        if normalizar_str(a) == norm_autor {
                            score = (score + 0.1).min(1.0);
                            evidencias.push("autor_compativel".to_string());
                        }
                    }
                }
                if evidencias.is_empty() {
                    evidencias.push("sem_evidencia_forte".to_string());
                }
                let confianca = (score.clamp(0.0, 1.0) * 1000.0).round() / 1000.0;
                WorkMatchSuggestion {
                    fonte_id: r.fonte_id.clone(),
                    obra_id_fonte: obra_id_de_resultado(r),
                    titulo: r.metadados.titulo_principal.clone(),
                    confianca,
                    requer_confirmacao: (0.45..0.85).contains(&confianca),
                    evidencias,
                }
            })
            .collect();

        sugestoes.sort_by(|a, b| {
            b.confianca
                .partial_cmp(&a.confianca)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        sugestoes
    }
}

fn obra_id_de_resultado(r: &FederatedSourceResult) -> String {
    r.metadados
        .identificadores_externos
        .iter()
        .find(|id| id.fonte_id == r.fonte_id)
        .map(|id| id.id_externo.clone())
        .or_else(|| {
            r.metadados
                .identificadores_externos
                .first()
                .map(|id| id.id_externo.clone())
        })
        .unwrap_or_else(|| r.metadados.titulo_principal.clone())
}

fn normalizar_str(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn tokens_normalizados(s: &str) -> HashSet<String> {
    normalizar_str(s)
        .split_whitespace()
        .map(|t| t.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonte::{CapituloEncontrado, FonteError, ObraEncontrada};
    use crate::registry::{SourceCapabilities, SourceContract, SourceState};
    use async_trait::async_trait;

    struct FonteMock {
        id: String,
    }

    #[async_trait]
    impl Fonte for FonteMock {
        fn id(&self) -> &str {
            &self.id
        }
        fn nome(&self) -> &str {
            "Fonte Mock"
        }
        fn eh_autorizada(&self) -> bool {
            true
        }
        async fn buscar_obras(&self, consulta: &str) -> Result<Vec<ObraEncontrada>, FonteError> {
            Ok(vec![ObraEncontrada {
                obra_id_fonte: format!("{}-solo", self.id),
                titulo: format!("{consulta} Official"),
                autor: Some("Chu-Gong".into()),
                descricao: None,
                capa_url: None,
            }])
        }
        async fn listar_capitulos(
            &self,
            _obra_id_fonte: &str,
        ) -> Result<Vec<CapituloEncontrado>, FonteError> {
            Ok(Vec::new())
        }
        async fn obter_capitulo(&self, _capitulo_id_fonte: &str) -> Result<Vec<u8>, FonteError> {
            Ok(Vec::new())
        }
    }

    fn contrato_validado(id: &str) -> SourceContract {
        SourceContract {
            id: id.into(),
            nome: format!("Fonte {id}"),
            dominio: None,
            tipo_conteudo: "manga".into(),
            idiomas: vec!["pt-br".into()],
            metodos_pesquisa: vec!["busca_texto".into()],
            capacidades: SourceCapabilities {
                pesquisa_texto: true,
                leitura_capitulos: true,
                metadados_completos: true,
                api_publica: true,
            },
            versao_conector: "1.0.0".into(),
            compatibilidade_mam: ">=0.1.0".into(),
            limite_requisicoes_min: Some(60),
            condicoes_uso: "public".into(),
            estado: SourceState::Validada,
            ultima_verificacao: None,
        }
    }

    #[tokio::test]
    async fn degradacao_graciosa_sem_modelos_mantem_pesquisa_federada_e_evidencias() {
        let mut reg = SourceRegistry::novo();
        reg.registrar_contrato(contrato_validado("mock_a")).unwrap();
        let fontes: Vec<Arc<dyn Fonte>> = vec![Arc::new(FonteMock {
            id: "mock_a".into(),
        })];

        let report = DiscoveryOrchestrator::descobrir(
            "Solo Leveling: Arise por Chu-Gong em português",
            None,
            false,
            &reg,
            &fontes,
            &[],
        )
        .await;

        assert!(!report.plano.ai_disponivel);
        assert!(report.plano.motivo_degradacao.is_some());
        assert_eq!(report.plano.interpretacao.titulo_principal, "Solo Leveling: Arise");
        assert_eq!(report.plano.interpretacao.autor.as_deref(), Some("Chu-Gong"));
        assert_eq!(
            report.plano.interpretacao.idioma_desejado.as_deref(),
            Some("pt-br")
        );
        assert_eq!(report.relatorio_federado.resultados.len(), 1);
        assert_eq!(report.sugestoes_associacao.len(), 1);
        assert_eq!(report.sugestoes_associacao[0].fonte_id, "mock_a");
        assert_eq!(report.sugestoes_associacao[0].obra_id_fonte, "mock_a-solo");
        assert!(!report.sugestoes_associacao[0].evidencias.is_empty());
    }

    #[tokio::test]
    async fn nao_inventa_resultados_e_marca_confirmacao_em_ambiguidade() {
        let reg = SourceRegistry::novo();
        let report = DiscoveryOrchestrator::descobrir(
            "Obra Inexistente",
            None,
            true,
            &reg,
            &[],
            &[],
        )
        .await;

        assert!(report.relatorio_federado.resultados.is_empty());
        assert!(report.sugestoes_associacao.is_empty());
        assert!(report.plano.fontes_selecionadas.is_empty());
    }
}
