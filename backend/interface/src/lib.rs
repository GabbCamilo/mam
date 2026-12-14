//! # mam-interface
//! Comandos e eventos Tauri para comunicação com o frontend (React + TypeScript).
//!
//! Depende de `mam-core` para tipos de identificador e tarefa.
//! Depende de `mam-database` para operações de persistência.
//! Depende de `mam-chapter` para detecção e gerenciamento de capítulos.
//!
//! As funções aqui são lógica de negócio pura (sem macro Tauri).
//! O macro #[command] é aplicado no src-tauri via wrappers.

pub mod bridge;

use std::sync::Arc;
use std::path::Path;

use mam_database::Database;
use mam_chapter::ChapterManager;
use mam_archive::{ArchiveManager, PaginaExtraida};
use mam_source_integration::SourceIntegrationManager;
use mam_source_integration::{FonteInfo, ObraBuscaResultado, CapituloBuscaResultado, StatusOperacao};
use mam_source_integration::extractors::{EntradaImportacao, ExtratorInfo, RegistroExtratores, ResultadoImportacao};
use mam_storage::CacheL1Lru;

/// Cache L1 LRU em memória para páginas extraídas sob demanda.
pub type CachePaginas = tokio::sync::Mutex<CacheL1Lru<String, PaginaExtraida>>;
use mam_core::{CapituloId, ObraId};
use mam_database::models::{Obra, ResultadoIA, Volume};
use mam_library::{DetalhesObra, LibraryManager};
use mam_transfer::{DiferencaBibliotecas, RelatorioTransferencia, TransferManager};
use mam_ai_engine::{AiEngineManager, ModeloInfo};

/// Retorna o status do banco de dados.
pub async fn db_health() -> String {
    "ok".to_string()
}

/// Lista todas as obras cadastradas na biblioteca.
pub async fn db_list_obras(db: Arc<Database>) -> Result<Vec<String>, String> {
    let obras = db.listar_obras().await.map_err(|e| e.to_string())?;
    Ok(obras.into_iter().map(|o| o.titulo).collect())
}

/// Detecta capítulos na biblioteca e os registra no banco.
pub async fn chapter_detectar(
    chapter_manager: Arc<ChapterManager>,
) -> Result<Vec<String>, String> {
    let detectados = chapter_manager.detectar_todos().await.map_err(|e| e.to_string())?;
    Ok(detectados
        .into_iter()
        .map(|d| format!("{} - {} ({} páginas)", d.obra_titulo, d.caminho_relativo, d.quantidade_paginas))
        .collect())
}

/// Lista capítulos de uma obra por título.
pub async fn chapter_listar_por_obra(
    db: Arc<Database>,
    obra_titulo: String,
) -> Result<Vec<String>, String> {
    let obra = db
        .buscar_obra_por_titulo(&obra_titulo)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Obra '{}' não encontrada", obra_titulo))?;

    let capitulos = db
        .listar_capitulos_obra(obra.id)
        .await
        .map_err(|e| e.to_string())?;

    Ok(capitulos
        .into_iter()
        .map(|c| format!("Capítulo {} - {} ({} páginas)", c.numero, c.caminho_relativo.as_str(), c.quantidade_paginas))
        .collect())
}

/// Retorna o caminho da raiz da biblioteca configurada.
pub async fn library_raiz(library_manager: Arc<LibraryManager>) -> Result<String, String> {
    Ok(library_manager.raiz().to_string_lossy().to_string())
}

fn sanitizar_nome_pasta_obra(titulo: &str) -> String {
    let limpo: String = titulo
        .trim()
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            _ => c,
        })
        .collect();
    let trimmed = limpo.trim().trim_matches('.').trim();
    if trimmed.is_empty() {
        "Obra_Sem_Titulo".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Cadastra uma nova obra na biblioteca, criando automaticamente sua pasta na raiz caso não informada.
pub async fn library_criar_obra(
    library_manager: Arc<LibraryManager>,
    titulo: String,
    caminho_relativo: String,
    origem: Option<String>,
) -> Result<Obra, String> {
    let titulo_limpo = titulo.trim().to_string();
    if titulo_limpo.is_empty() {
        return Err("Informe o título da obra.".to_string());
    }
    let caminho_final = if caminho_relativo.trim().is_empty() {
        format!("Manga/{}", sanitizar_nome_pasta_obra(&titulo_limpo))
    } else {
        caminho_relativo.trim().replace('\\', "/")
    };

    let pasta_abs = library_manager.raiz().join(&caminho_final);
    std::fs::create_dir_all(&pasta_abs)
        .map_err(|e| format!("Falha ao criar pasta da obra em '{}': {}", pasta_abs.display(), e))?;

    library_manager
        .criar_obra(titulo_limpo, caminho_final, origem.or_else(|| Some("manual".to_string())))
        .await
        .map_err(|e| e.to_string())
}

/// Lista todas as obras cadastradas no catálogo da biblioteca.
pub async fn library_listar_obras(
    library_manager: Arc<LibraryManager>,
) -> Result<Vec<Obra>, String> {
    library_manager
        .listar_obras()
        .await
        .map_err(|e| e.to_string())
}

/// Obtém os detalhes completos de uma obra (volumes + capítulos híbridos).
pub async fn library_obter_detalhes_obra(
    library_manager: Arc<LibraryManager>,
    obra_id: String,
) -> Result<DetalhesObra, String> {
    let id = ObraId::from_string(obra_id);
    library_manager
        .obter_detalhes_obra(id)
        .await
        .map_err(|e| e.to_string())
}

/// Cria um volume vinculado a uma obra existente.
pub async fn library_criar_volume(
    library_manager: Arc<LibraryManager>,
    obra_id: String,
    numero: i32,
    titulo: Option<String>,
    caminho_relativo: String,
) -> Result<Volume, String> {
    let id = ObraId::from_string(obra_id);
    library_manager
        .criar_volume(id, numero, titulo, caminho_relativo)
        .await
        .map_err(|e| e.to_string())
}

/// Atualiza os metadados complementares JSON de uma obra.
pub async fn library_atualizar_metadados(
    library_manager: Arc<LibraryManager>,
    obra_id: String,
    metadados_json: String,
) -> Result<(), String> {
    let id = ObraId::from_string(obra_id);
    library_manager
        .atualizar_metadados_obra(id, &metadados_json)
        .await
        .map_err(|e| e.to_string())
}

/// Cria um arquivo CBZ a partir de um diretório de imagens.
pub async fn archive_criar_cbz(
    archive_manager: Arc<ArchiveManager>,
    imagens_dir: String,
    caminho_destino: String,
) -> Result<String, String> {
    let imagens_path = Path::new(&imagens_dir);
    let destino_path = Path::new(&caminho_destino);

    let resultado = archive_manager
        .criar_cbz_de_imagens(imagens_path, destino_path)
        .await
        .map_err(|e| e.to_string())?;

    Ok(format!(
        "CBZ criado: {} ({} páginas, hash: {})",
        resultado.caminho_destino,
        resultado.quantidade_paginas,
        &resultado.hash_sha256[..8]
    ))
}

/// Lê um arquivo CBZ existente e retorna informações das páginas.
pub async fn archive_ler_cbz(
    archive_manager: Arc<ArchiveManager>,
    caminho_cbz: String,
) -> Result<String, String> {
    let cbz = archive_manager
        .ler_cbz(Path::new(&caminho_cbz))
        .await
        .map_err(|e| e.to_string())?;

    Ok(format!(
        "CBZ: {} - {} páginas, {} ausentes",
        cbz.caminho,
        cbz.quantidade_paginas,
        cbz.paginas_ausentes.len()
    ))
}

/// Valida a integridade de um arquivo CBZ.
pub async fn archive_validar_cbz(
    archive_manager: Arc<ArchiveManager>,
    caminho_cbz: String,
) -> Result<bool, String> {
    archive_manager
        .validar_cbz(Path::new(&caminho_cbz))
        .await
        .map_err(|e| e.to_string())
}

/// Lista fontes registradas no gerenciador de integração.
pub async fn source_listar_fontes(
    source_manager: Arc<SourceIntegrationManager>,
) -> Result<Vec<FonteInfo>, String> {
    Ok(source_manager.listar_fontes().await)
}

fn filtrar_e_ordenar_por_relevancia(
    obras: Vec<ObraBuscaResultado>,
    consulta: &str,
) -> Vec<ObraBuscaResultado> {
    let q_lower = consulta.trim().to_lowercase();
    let tokens: Vec<&str> = q_lower
        .split_whitespace()
        .filter(|t| t.chars().count() >= 2)
        .collect();
    if tokens.is_empty() {
        return obras;
    }

    let mut pontuados: Vec<(usize, ObraBuscaResultado)> = obras
        .into_iter()
        .filter_map(|o| {
            let t_lower = o.titulo.to_lowercase();
            let hits = tokens.iter().filter(|tok| t_lower.contains(*tok)).count();
            if hits == 0 {
                return None;
            }
            let bonus_exato = if t_lower.contains(&q_lower) { 10 } else { 0 };
            Some((hits * 10 + bonus_exato, o))
        })
        .collect();

    pontuados.sort_by(|a, b| b.0.cmp(&a.0));
    pontuados.into_iter().map(|(_, o)| o).collect()
}

async fn conector_habilitado_busca(
    library_manager: &LibraryManager,
    conector_id: &str,
    padrao: bool,
) -> bool {
    let chave = format!("conector:habilitado:{}", conector_id);
    match library_manager.db().obter_configuracao(&chave).await {
        Ok(Some(v)) => v.trim().eq_ignore_ascii_case("true"),
        _ => padrao,
    }
}

async fn aplicar_preferencias_conectores(
    library_manager: &LibraryManager,
    cat: &mut mam_source_integration::connectors::CatalogoConectores,
) {
    for site in &mut cat.sites {
        site.habilitado = conector_habilitado_busca(library_manager, &site.id, site.habilitado).await;
    }
}

/// Busca obras por título usando um conector específico (`universal`, `mangadex`, `mangafire` ou conector web com `url_busca`).
pub async fn source_buscar_obras_por_conector(
    source_manager: Arc<SourceIntegrationManager>,
    library_manager: Arc<LibraryManager>,
    conector_id: String,
    consulta: String,
) -> Result<Vec<ObraBuscaResultado>, String> {
    if conector_id == "mangadex" {
        return source_buscar_obras(source_manager, consulta).await;
    }
    if conector_id == "mangax" {
        return mam_source_integration::extractors::mangax::buscar_obras_mangax(&consulta)
            .await
            .map_err(|e| e.to_string());
    }
    let mut cat = mam_source_integration::connectors::GerenciadorConectores::carregar(Some(
        library_manager.raiz(),
    ));
    aplicar_preferencias_conectores(&library_manager, &mut cat).await;
    if conector_id == "universal" {
        let mut set = tokio::task::JoinSet::new();
        let sm_md = source_manager.clone();
        let q_md = consulta.clone();
        set.spawn(async move {
            source_buscar_obras(sm_md, q_md).await.unwrap_or_default()
        });

        let mangax_habilitado = cat
            .sites
            .iter()
            .find(|s| s.id == "mangax")
            .map(|s| s.habilitado)
            .unwrap_or(false);
        if mangax_habilitado {
            let q_mx = consulta.clone();
            set.spawn(async move {
                mam_source_integration::extractors::mangax::buscar_obras_mangax(&q_mx)
                    .await
                    .unwrap_or_default()
            });
        }

        for site in cat
            .sites
            .into_iter()
            .filter(|s| {
                s.habilitado
                    && s.id != "mangadex"
                    && s.id != "mangax"
                    && (s.api_busca.is_some() || s.url_busca.is_some())
            })
        {
            let q = consulta.clone();
            set.spawn(async move {
                let inicio = std::time::Instant::now();
                if let Some(ref api_cfg) = site.api_busca {
                    if let Ok(obras) =
                        mam_source_integration::api_executor::ExecutorApiConector::buscar(
                            &site.id, api_cfg, &q,
                        )
                        .await
                    {
                        if !obras.is_empty() {
                            mam_source_integration::health_monitor::SourceHealthMonitor::global()
                                .registrar_sucesso(&site.id, inicio.elapsed().as_millis() as u64);
                            return obras;
                        }
                    }
                }
                if site.url_busca.is_none() {
                    return Vec::new();
                }
                let res = tokio::time::timeout(
                    std::time::Duration::from_secs(35),
                    mam_source_integration::connectors::GerenciadorConectores::buscar_obras_via_cdp(
                        &site, &q,
                    ),
                )
                .await;
                let lat = inicio.elapsed().as_millis() as u64;
                match res {
                    Ok(Ok(obras)) => {
                        mam_source_integration::health_monitor::SourceHealthMonitor::global()
                            .registrar_sucesso(&site.id, lat);
                        obras
                    }
                    Ok(Err(e)) => {
                        mam_source_integration::health_monitor::SourceHealthMonitor::global()
                            .registrar_falha(&site.id, lat, &e.to_string(), false);
                        Vec::new()
                    }
                    Err(_) => {
                        mam_source_integration::health_monitor::SourceHealthMonitor::global()
                            .registrar_falha(&site.id, lat, "Timeout CDP após 35s", false);
                        Vec::new()
                    }
                }
            });
        }

        let mut consolidado = Vec::new();
        while let Some(res) = set.join_next().await {
            if let Ok(lista) = res {
                consolidado.extend(lista);
            }
        }
        return Ok(filtrar_e_ordenar_por_relevancia(consolidado, &consulta));
    }

    let conector = cat
        .sites
        .into_iter()
        .find(|s| s.id == conector_id)
        .ok_or_else(|| format!("Conector '{}' não encontrado", conector_id))?;

    if let Some(ref api_cfg) = conector.api_busca {
        if let Ok(obras) =
            mam_source_integration::api_executor::ExecutorApiConector::buscar(&conector.id, api_cfg, &consulta)
                .await
        {
            if !obras.is_empty() {
                return Ok(obras);
            }
        }
    }

    if conector.url_busca.is_none() {
        if let Ok(Some(api_sint)) =
            mam_source_integration::connectors::GerenciadorConectores::sintetizar_api_busca_via_ai(
                library_manager.raiz(),
                &conector,
                &consulta,
            )
            .await
        {
            return mam_source_integration::api_executor::ExecutorApiConector::buscar(
                &conector.id,
                &api_sint,
                &consulta,
            )
            .await
            .map_err(|e| e.to_string());
        }
    }

    mam_source_integration::connectors::GerenciadorConectores::buscar_obras_via_cdp(
        &conector, &consulta,
    )
    .await
    .map(|lista| filtrar_e_ordenar_por_relevancia(lista, &consulta))
    .map_err(|e| e.to_string())
}

/// Lista capítulos de uma obra a partir de um conector (`mangadex` via API ou conector web via CDP/HTML).
pub async fn source_listar_capitulos_por_conector(
    source_manager: Arc<SourceIntegrationManager>,
    fonte_id: String,
    obra_id_fonte: String,
) -> Result<Vec<CapituloBuscaResultado>, String> {
    if fonte_id == "mangadex" {
        return source_listar_capitulos(source_manager, fonte_id, obra_id_fonte).await;
    }
    let mut res = mam_source_integration::extractors::descobrir_capitulos_por_link_com_opcoes(
        &obra_id_fonte,
        None,
        Some("pt-br"),
    )
    .await
    .map_err(|e| e.to_string())?;
    for cap in &mut res.capitulos {
        if cap.fonte_id == "extrator-link" && !fonte_id.trim().is_empty() {
            cap.fonte_id = fonte_id.clone();
        }
    }
    Ok(res.capitulos)
}

/// Lista os conectores declarativos ativos (`System/connectors/sites.json` > padrão),
/// aplicando as preferências persistidas de habilitação na busca universal.
pub async fn source_listar_conectores(
    library_manager: Arc<LibraryManager>,
) -> Result<mam_source_integration::connectors::CatalogoConectores, String> {
    let mut cat = mam_source_integration::connectors::GerenciadorConectores::carregar(Some(
        library_manager.raiz(),
    ));
    aplicar_preferencias_conectores(&library_manager, &mut cat).await;
    Ok(cat)
}

/// Habilita ou desabilita um conector para uso na busca universal e pesquisa federada.
pub async fn source_definir_conector_habilitado(
    library_manager: Arc<LibraryManager>,
    conector_id: String,
    habilitado: bool,
) -> Result<mam_source_integration::connectors::CatalogoConectores, String> {
    let id_limpo = conector_id.trim();
    if id_limpo.is_empty() {
        return Err("ID do conector inválido".to_string());
    }
    let chave = format!("conector:habilitado:{}", id_limpo);
    library_manager
        .db()
        .salvar_configuracao(&chave, if habilitado { "true" } else { "false" })
        .await
        .map_err(|e| e.to_string())?;
    source_listar_conectores(library_manager).await
}

/// Retorna métricas passivas de saúde operacional das fontes observadas em requisições reais.
pub async fn source_saude_fontes(
) -> Result<Vec<mam_source_integration::health_monitor::SourceHealthMetrics>, String> {
    Ok(mam_source_integration::health_monitor::SourceHealthMonitor::global().listar_todos())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FederatedDiscoveryResponse {
    pub relatorio: mam_source_integration::orchestrator::OrchestratedDiscoveryReport,
    pub saude_fontes: Vec<mam_source_integration::health_monitor::SourceHealthMetrics>,
    pub resultados_offline: Vec<mam_database::OfflineDiscoveryEntry>,
}

/// Executa pesquisa federada orquestrada entre múltiplas fontes autorizadas,
/// incluindo coleta passiva de saúde, sugestões de equivalência e fallback offline.
pub async fn source_pesquisa_federada(
    library_manager: Arc<LibraryManager>,
    consulta: String,
    idioma_preferido: Option<String>,
    usar_ai: bool,
) -> Result<FederatedDiscoveryResponse, String> {
    let raiz = library_manager.raiz();
    let mut registry = mam_source_integration::registry::SourceRegistry::carregar_de_biblioteca(Some(raiz));
    let mut cat = mam_source_integration::connectors::GerenciadorConectores::carregar(Some(raiz));
    aplicar_preferencias_conectores(&library_manager, &mut cat).await;
    for site in &cat.sites {
        if site.id == "mangadex" {
            if !site.habilitado {
                let _ = registry.definir_estado(
                    "mangadex",
                    mam_source_integration::registry::SourceState::Desativada,
                );
            }
            continue;
        }
        let contrato = mam_source_integration::registry::SourceContract::from_conector_config(site);
        let _ = registry.registrar_contrato(contrato);
    }
    let fontes_prog: Vec<Arc<dyn mam_source_integration::Fonte>> =
        vec![Arc::new(mam_source_integration::mangadex::MangaDexFonte::nova())];

    let relatorio = mam_source_integration::orchestrator::DiscoveryOrchestrator::descobrir(
        &consulta,
        idioma_preferido.as_deref(),
        usar_ai,
        &registry,
        &fontes_prog,
        &cat.sites,
    )
    .await;

    let saude_fontes =
        mam_source_integration::health_monitor::SourceHealthMonitor::global().listar_todos();
    let resultados_offline = library_manager
        .db()
        .pesquisar_indice_offline(&consulta, 10)
        .await
        .unwrap_or_default();

    Ok(FederatedDiscoveryResponse {
        relatorio,
        saude_fontes,
        resultados_offline,
    })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct RelatorioOtimizacaoEspaco {
    pub cache_expirado_removido: usize,
    pub temporarios_removidos: usize,
    pub bytes_liberados: u64,
    pub ai_engine_encerrado: bool,
}

/// Libera espaço em disco e RAM: expurga cache expirado, remove `.tmp` órfãos,
/// compacta SQLite (`WAL checkpoint` + `VACUUM`) e encerra o AI Engine se ocioso.
pub async fn system_otimizar_espaco(
    library_manager: Arc<LibraryManager>,
    ai_manager: Arc<mam_ai_engine::AiEngineManager>,
) -> Result<RelatorioOtimizacaoEspaco, String> {
    let db = library_manager.db();
    let cache_expirado_removido = db.expurgar_cache_expirado().await.unwrap_or(0);

    let mut temporarios_removidos = 0usize;
    let mut bytes_liberados = 0u64;
    let raiz = library_manager.raiz().to_path_buf();

    if let Ok(entries) = std::fs::read_dir(&raiz) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() && p.extension().is_some_and(|e| e == "tmp") {
                if let Ok(meta) = entry.metadata() {
                    bytes_liberados += meta.len();
                }
                if std::fs::remove_file(&p).is_ok() {
                    temporarios_removidos += 1;
                }
            }
        }
    }

    let db_path = raiz.join("System").join("database.db");
    let antes_db = std::fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0);
    db.compactar_banco().await.map_err(|e| e.to_string())?;
    let depois_db = std::fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0);
    bytes_liberados += antes_db.saturating_sub(depois_db);

    let ai_engine_encerrado = ai_manager
        .encerrar_se_ocioso(std::time::Duration::from_secs(60))
        .await;

    Ok(RelatorioOtimizacaoEspaco {
        cache_expirado_removido,
        temporarios_removidos,
        bytes_liberados,
        ai_engine_encerrado,
    })
}

/// Verifica se há atualização disponível para os conectores no manifesto oficial.
pub async fn source_verificar_atualizacao_conectores(
    library_manager: Arc<LibraryManager>,
    manifest_url: Option<String>,
) -> Result<mam_source_integration::connectors::StatusAtualizacaoConectores, String> {
    mam_source_integration::connectors::GerenciadorConectores::verificar_atualizacao_remota(
        Some(library_manager.raiz()),
        manifest_url.as_deref(),
    )
    .await
    .map_err(|e| e.to_string())
}

/// Baixa e aplica atomicamente a atualização de conectores preservando toda a `MAM_LIBRARY`.
pub async fn source_atualizar_conectores_remoto(
    library_manager: Arc<LibraryManager>,
    manifest_url: Option<String>,
) -> Result<mam_source_integration::connectors::CatalogoConectores, String> {
    mam_source_integration::connectors::GerenciadorConectores::atualizar_remoto(
        library_manager.raiz(),
        manifest_url.as_deref(),
    )
    .await
    .map_err(|e| e.to_string())
}

/// Importa manualmente um catálogo JSON de conectores (modo offline) preservando a biblioteca.
pub async fn source_importar_conector_json(
    library_manager: Arc<LibraryManager>,
    conteudo_json: String,
) -> Result<mam_source_integration::connectors::CatalogoConectores, String> {
    mam_source_integration::connectors::GerenciadorConectores::salvar_catalogo_atomico(
        library_manager.raiz(),
        &conteudo_json,
        None,
    )
    .map_err(|e| e.to_string())
}

/// Busca obras por título em fontes autorizadas.
pub async fn source_buscar_obras(
    source_manager: Arc<SourceIntegrationManager>,
    consulta: String,
) -> Result<Vec<ObraBuscaResultado>, String> {
    source_manager
        .buscar_obras(&consulta)
        .await
        .map_err(|e| e.to_string())
}

/// Lista capítulos de uma obra em uma fonte específica.
pub async fn source_listar_capitulos(
    source_manager: Arc<SourceIntegrationManager>,
    fonte_id: String,
    obra_id_fonte: String,
) -> Result<Vec<CapituloBuscaResultado>, String> {
    source_manager
        .listar_capitulos(&fonte_id, &obra_id_fonte)
        .await
        .map_err(|e| e.to_string())
}

/// Verifica se um capítulo já está arquivado (detecção de duplicata).
pub async fn source_verificar_duplicatas(
    source_manager: Arc<SourceIntegrationManager>,
    caminho_relativo: String,
) -> Result<bool, String> {
    source_manager
        .capitulo_ja_arquivado(&caminho_relativo)
        .await
        .map_err(|e| e.to_string())
}

/// Inicia uma operação de arquivamento real de capítulos para a biblioteca.
pub async fn source_arquivar_capitulos(
    source_manager: Arc<SourceIntegrationManager>,
    library_manager: Arc<LibraryManager>,
    obra_titulo: String,
    capitulos: Vec<CapituloBuscaResultado>,
    capa_url: Option<String>,
) -> Result<String, String> {
    source_manager
        .arquivar_para_biblioteca_com_capa(
            library_manager.raiz(),
            obra_titulo,
            capitulos,
            capa_url,
        )
        .await
        .map_err(|e| e.to_string())
}

/// Inicia uma operação de arquivamento em segundo plano e retorna imediatamente o `id_operacao`.
pub async fn source_iniciar_arquivamento(
    source_manager: Arc<SourceIntegrationManager>,
    library_manager: Arc<LibraryManager>,
    obra_titulo: String,
    capitulos: Vec<CapituloBuscaResultado>,
    capa_url: Option<String>,
) -> Result<String, String> {
    let id_operacao = source_manager
        .iniciar_operacao_arquivamento(obra_titulo.clone(), capitulos.clone())
        .await
        .map_err(|e| e.to_string())?;

    let id_clone = id_operacao.clone();
    let raiz = library_manager.raiz().to_path_buf();
    tokio::spawn(async move {
        let _ = source_manager
            .executar_arquivamento_operacao(&id_clone, &raiz, obra_titulo, capitulos, capa_url)
            .await;
    });

    Ok(id_operacao)
}

/// Lista todas as operações de arquivamento (em andamento, pausadas e concluídas).
pub async fn source_listar_operacoes(
    source_manager: Arc<SourceIntegrationManager>,
) -> Result<Vec<StatusOperacao>, String> {
    let _ = source_manager.carregar_operacoes_pausadas_do_banco().await;
    Ok(source_manager.listar_operacoes().await)
}

/// Pausa uma operação de arquivamento ativa.
pub async fn source_pausar_operacao(
    source_manager: Arc<SourceIntegrationManager>,
    id_operacao: String,
) -> Result<(), String> {
    source_manager
        .pausar_operacao(&id_operacao)
        .await
        .map_err(|e| e.to_string())
}

/// Retoma (despausa) uma operação de arquivamento pausada (inclusive após reinício do app).
pub async fn source_retomar_operacao(
    source_manager: Arc<SourceIntegrationManager>,
    library_manager: Arc<LibraryManager>,
    id_operacao: String,
) -> Result<(), String> {
    if let Some((obra_titulo, capitulos, capa_url)) = source_manager
        .preparar_retomada_operacao(&id_operacao)
        .await
        .map_err(|e| e.to_string())?
    {
        let raiz = library_manager.raiz().to_path_buf();
        tokio::spawn(async move {
            let _ = source_manager
                .executar_arquivamento_operacao(&id_operacao, &raiz, obra_titulo, capitulos, capa_url)
                .await;
        });
    }
    Ok(())
}

/// Cancela uma operação de arquivamento aplicando rollback completo (estilo Docker).
pub async fn source_cancelar_operacao(
    source_manager: Arc<SourceIntegrationManager>,
    library_manager: Arc<LibraryManager>,
    id_operacao: String,
) -> Result<(), String> {
    source_manager
        .cancelar_operacao(&id_operacao, library_manager.raiz())
        .await
        .map_err(|e| e.to_string())
}

/// Remove da memória operações já finalizadas ou canceladas (preserva ativas e pausadas).
pub async fn source_limpar_operacoes_finalizadas(
    source_manager: Arc<SourceIntegrationManager>,
) -> usize {
    source_manager.limpar_operacoes_finalizadas().await
}

/// Baixa uma imagem de capa pelo backend Rust (evitando bloqueio de Referer/CSP no WebView).
pub async fn source_obter_capa(url: String) -> Result<String, String> {
    mam_source_integration::baixar_imagem_data_url(&url)
        .await
        .map_err(|e| e.to_string())
}

fn extrair_titulo_e_capitulo_arquivo(nome_arquivo: &str) -> (String, i32) {
    let sem_ext = Path::new(nome_arquivo)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Obra Importada");

    // Extrair número após #, Cap, Ch ou último bloco numérico antes de parênteses
    let mut numero: Option<i32> = None;
    let mut limpo = String::new();
    let mut dentro_par = 0i32;
    let mut dentro_col = 0i32;
    for ch in sem_ext.chars() {
        match ch {
            '(' => dentro_par += 1,
            ')' => dentro_par = (dentro_par - 1).max(0),
            '[' => dentro_col += 1,
            ']' => dentro_col = (dentro_col - 1).max(0),
            _ if dentro_par == 0 && dentro_col == 0 => limpo.push(ch),
            _ => {}
        }
    }

    if let Some(pos) = limpo.find('#') {
        let digitos: String = limpo[pos + 1..]
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if let Ok(n) = digitos.parse::<i32>() {
            numero = Some(n);
        }
        limpo = limpo[..pos].trim().to_string();
    }

    if numero.is_none() {
        let tokens: Vec<&str> = limpo.split_whitespace().collect();
        if let Some(ultimo) = tokens.last() {
            let digitos: String = ultimo.chars().filter(|c| c.is_ascii_digit()).collect();
            if !digitos.is_empty() && digitos.len() == ultimo.len() {
                if let Ok(n) = digitos.parse::<i32>() {
                    numero = Some(n);
                    limpo = tokens[..tokens.len() - 1].join(" ");
                }
            }
        }
    }

    let titulo = limpo
        .trim_matches(|c: char| c == '-' || c == '_' || c.is_whitespace())
        .to_string();
    let titulo_final = if titulo.is_empty() {
        "Obra Importada".to_string()
    } else {
        titulo
    };
    (titulo_final, numero.unwrap_or(1).max(1))
}

fn coletar_imagens_recursivo(dir: &Path, saida: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<std::path::PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            coletar_imagens_recursivo(&p, saida);
        } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
            if matches!(
                ext.to_lowercase().as_str(),
                "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "avif"
            ) {
                saida.push(p);
            }
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EntradaDiretorio {
    pub nome: String,
    pub caminho: String,
    pub eh_diretorio: bool,
    pub tamanho_bytes: u64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ListagemDiretorio {
    pub caminho_atual: String,
    pub pai: Option<String>,
    pub atalhos: Vec<EntradaDiretorio>,
    pub itens: Vec<EntradaDiretorio>,
}

/// Abre o seletor de arquivos nativo do sistema operacional para escolher um `.cbz` ou `.cbr`.
pub async fn system_selecionar_arquivo_local() -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(|| {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let script = r#"
Add-Type -AssemblyName System.Windows.Forms
$dlg = New-Object System.Windows.Forms.OpenFileDialog
$dlg.Title = 'Selecionar arquivo .CBZ ou .CBR'
$dlg.Filter = 'Arquivos de Mangá (*.cbz;*.cbr)|*.cbz;*.cbr|Todos os arquivos (*.*)|*.*'
$downloads = Join-Path $env:USERPROFILE 'Downloads'
if (Test-Path $downloads) { $dlg.InitialDirectory = $downloads }
$owner = New-Object System.Windows.Forms.Form
$owner.TopMost = $true
if ($dlg.ShowDialog($owner) -eq [System.Windows.Forms.DialogResult]::OK) {
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
    Write-Output $dlg.FileName
}
"#;
            let out = std::process::Command::new("powershell")
                .args(["-NoProfile", "-STA", "-Command", script])
                .creation_flags(0x08000000)
                .output()
                .map_err(|e| format!("Falha ao abrir seletor de arquivos: {}", e))?;
            if !out.status.success() {
                return Err("Não foi possível abrir o seletor de arquivos do Windows.".to_string());
            }
            let selecionado = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if selecionado.is_empty() {
                Ok(None)
            } else {
                Ok(Some(selecionado))
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            for (bin, args) in [
                (
                    "zenity",
                    vec![
                        "--file-selection",
                        "--title=Selecionar arquivo .CBZ ou .CBR",
                        "--file-filter=Arquivos de Mangá (*.cbz *.cbr) | *.cbz *.cbr",
                    ],
                ),
                ("kdialog", vec!["--getopenfilename", ".", "*.cbz *.cbr"]),
            ] {
                if let Ok(out) = std::process::Command::new(bin).args(&args).output() {
                    if out.status.success() {
                        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        return Ok(if s.is_empty() { None } else { Some(s) });
                    }
                    return Ok(None);
                }
            }
            Err("Nenhum seletor gráfico (zenity/kdialog) encontrado; use o navegador de pastas abaixo.".to_string())
        }
    })
    .await
    .map_err(|e| format!("Falha na tarefa do seletor: {}", e))?
}

/// Lista pastas e arquivos `.cbz`/`.cbr` de um diretório local para navegação no modal de importação.
pub async fn system_listar_diretorio(caminho: Option<String>) -> Result<ListagemDiretorio, String> {
    tokio::task::spawn_blocking(move || {
        let mut atalhos: Vec<EntradaDiretorio> = Vec::new();
        if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
            let home_path = std::path::PathBuf::from(home);
            for (label, sub) in [
                ("Downloads", "Downloads"),
                ("Documentos", "Documents"),
                ("Área de Trabalho", "Desktop"),
            ] {
                let p = home_path.join(sub);
                if p.is_dir() {
                    atalhos.push(EntradaDiretorio {
                        nome: label.to_string(),
                        caminho: p.to_string_lossy().to_string(),
                        eh_diretorio: true,
                        tamanho_bytes: 0,
                    });
                }
            }
        }
        #[cfg(windows)]
        {
            for letra in b'C'..=b'Z' {
                let drv = format!("{}:\\", letra as char);
                let p = std::path::Path::new(&drv);
                if p.is_dir() {
                    atalhos.push(EntradaDiretorio {
                        nome: format!("{}:", letra as char),
                        caminho: drv,
                        eh_diretorio: true,
                        tamanho_bytes: 0,
                    });
                }
            }
        }

        let alvo = caminho
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_dir())
            .or_else(|| atalhos.first().map(|a| std::path::PathBuf::from(&a.caminho)))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")));

        let pai = alvo.parent().map(|p| p.to_string_lossy().to_string());
        let mut pastas: Vec<EntradaDiretorio> = Vec::new();
        let mut arquivos: Vec<EntradaDiretorio> = Vec::new();

        let entries = std::fs::read_dir(&alvo)
            .map_err(|e| format!("Não foi possível abrir '{}': {}", alvo.display(), e))?;
        for entry in entries.flatten() {
            let path = entry.path();
            let nome = entry.file_name().to_string_lossy().to_string();
            if nome.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                pastas.push(EntradaDiretorio {
                    nome,
                    caminho: path.to_string_lossy().to_string(),
                    eh_diretorio: true,
                    tamanho_bytes: 0,
                });
            } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if ext.eq_ignore_ascii_case("cbz") || ext.eq_ignore_ascii_case("cbr") {
                    let tam = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    arquivos.push(EntradaDiretorio {
                        nome,
                        caminho: path.to_string_lossy().to_string(),
                        eh_diretorio: false,
                        tamanho_bytes: tam,
                    });
                }
            }
        }

        pastas.sort_by(|a, b| a.nome.to_lowercase().cmp(&b.nome.to_lowercase()));
        arquivos.sort_by(|a, b| a.nome.to_lowercase().cmp(&b.nome.to_lowercase()));
        pastas.extend(arquivos);

        Ok(ListagemDiretorio {
            caminho_atual: alvo.to_string_lossy().to_string(),
            pai,
            atalhos,
            itens: pastas,
        })
    })
    .await
    .map_err(|e| format!("Falha ao listar diretório: {}", e))?
}

/// Importa um arquivo `.cbz` ou `.cbr` local do PC para a biblioteca MAM (convertendo `.cbr` para `.cbz`).
pub async fn library_importar_arquivo_local(
    library_manager: Arc<LibraryManager>,
    chapter_manager: Arc<ChapterManager>,
    archive_manager: Arc<ArchiveManager>,
    caminho_arquivo: String,
    obra_titulo: Option<String>,
    numero_capitulo: Option<i32>,
) -> Result<String, String> {
    let origem = Path::new(caminho_arquivo.trim().trim_matches('"'));
    if !origem.is_file() {
        return Err(format!("Arquivo não encontrado: {}", origem.display()));
    }

    let nome_arq = origem
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("capitulo");
    let (titulo_inferido, num_inferido) = extrair_titulo_e_capitulo_arquivo(nome_arq);
    let titulo_final = obra_titulo
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(titulo_inferido);
    let numero_final = numero_capitulo.filter(|&n| n > 0).unwrap_or(num_inferido);

    let sanitizado = mam_source_integration::sanitizar_nome(&titulo_final);
    let pasta_obra = library_manager.raiz().join("Manga").join(&sanitizado);
    std::fs::create_dir_all(&pasta_obra).map_err(|e| format!("Erro ao criar pasta da obra: {}", e))?;
    let destino_cbz = pasta_obra.join(format!("Capitulo_{:04}.cbz", numero_final));

    // Verificar assinatura mágica (ZIP = PK\x03\x04)
    let mut header = [0u8; 4];
    {
        use std::io::Read;
        let mut f = std::fs::File::open(origem).map_err(|e| format!("Erro ao abrir arquivo: {}", e))?;
        let _ = f.read(&mut header);
    }
    let eh_zip = header.starts_with(&[0x50, 0x4B, 0x03, 0x04]);

    if eh_zip {
        std::fs::copy(origem, &destino_cbz)
            .map_err(|e| format!("Erro ao copiar CBZ: {}", e))?;
        let lido = archive_manager
            .ler_cbz(&destino_cbz)
            .await
            .map_err(|e| e.to_string())?;
        let _ = chapter_manager.detectar_todos().await;
        return Ok(format!(
            "Importado '{}' Cap. {} ({} páginas) -> Manga/{}/Capitulo_{:04}.cbz",
            titulo_final, numero_final, lido.quantidade_paginas, sanitizado, numero_final
        ));
    }

    // Extrair .cbr (RAR) usando tar (bsdtar nativo do Windows 11/Linux), 7z ou unrar
    let temp_base = std::env::temp_dir().join(format!("mam_cbr_{}", uuid::Uuid::new_v4()));
    let temp_extract = temp_base.join("extract");
    let temp_flat = temp_base.join("flat");
    std::fs::create_dir_all(&temp_extract).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&temp_flat).map_err(|e| e.to_string())?;

    let origem_owned = origem.to_path_buf();
    let extract_owned = temp_extract.clone();
    let extraido_ok = tokio::task::spawn_blocking(move || {
        let tentativas: Vec<(&str, Vec<String>)> = vec![
            (
                "tar",
                vec![
                    "-xf".to_string(),
                    origem_owned.to_string_lossy().to_string(),
                    "-C".to_string(),
                    extract_owned.to_string_lossy().to_string(),
                ],
            ),
            (
                "7z",
                vec![
                    "x".to_string(),
                    "-y".to_string(),
                    format!("-o{}", extract_owned.to_string_lossy()),
                    origem_owned.to_string_lossy().to_string(),
                ],
            ),
            (
                "unrar",
                vec![
                    "x".to_string(),
                    "-y".to_string(),
                    origem_owned.to_string_lossy().to_string(),
                    extract_owned.to_string_lossy().to_string(),
                ],
            ),
        ];

        for (bin, args) in tentativas {
            let mut cmd = std::process::Command::new(bin);
            cmd.args(&args);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x08000000);
            }
            if let Ok(status) = cmd.status() {
                if status.success() {
                    return Ok(());
                }
            }
        }
        Err("Não foi possível extrair o arquivo .cbr (verifique se tar/7z/unrar está disponível no sistema).".to_string())
    })
    .await
    .map_err(|e| format!("Falha na tarefa de extração: {}", e))?;

    if let Err(e) = extraido_ok {
        let _ = std::fs::remove_dir_all(&temp_base);
        return Err(e);
    }

    let mut imagens = Vec::new();
    coletar_imagens_recursivo(&temp_extract, &mut imagens);
    if imagens.is_empty() {
        let _ = std::fs::remove_dir_all(&temp_base);
        return Err("Nenhuma imagem encontrada dentro do arquivo .cbr.".to_string());
    }

    for (idx, img) in imagens.iter().enumerate() {
        let ext = img.extension().and_then(|e| e.to_str()).unwrap_or("jpg");
        let dest_img = temp_flat.join(format!("{:04}.{}", idx + 1, ext));
        std::fs::copy(img, &dest_img).map_err(|e| e.to_string())?;
    }

    let criado = archive_manager
        .criar_cbz_de_imagens(&temp_flat, &destino_cbz)
        .await
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&temp_base);
    let _ = chapter_manager.detectar_todos().await;

    Ok(format!(
        "CBR convertido e importado: '{}' Cap. {} ({} páginas) -> Manga/{}/Capitulo_{:04}.cbz",
        titulo_final, numero_final, criado.quantidade_paginas, sanitizado, numero_final
    ))
}

/// Descobre a obra e seus capítulos a partir do link principal da obra (ex.: MangaFire / MangaLivre).
pub async fn source_descobrir_por_link(
    library_manager: Arc<LibraryManager>,
    url_obra: String,
    html: Option<String>,
    idioma_preferido: Option<String>,
) -> Result<mam_source_integration::extractors::ObraExtraidaPorLink, String> {
    mam_source_integration::extractors::descobrir_capitulos_por_link_com_biblioteca(
        &url_obra,
        html.as_deref(),
        idioma_preferido.as_deref(),
        Some(library_manager.raiz()),
    )
    .await
    .map_err(|e| e.to_string())
}

/// Resumo de uma obra na Biblioteca com contagem de capítulos e capa em destaque.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ObraResumo {
    pub obra: Obra,
    pub total_capitulos: usize,
    pub capa_data_url: Option<String>,
    #[serde(default)]
    pub capas_grupo: Vec<String>,
    #[serde(default)]
    pub ultima_atualizacao: String,
}

/// Lista todas as obras da Biblioteca com total de capítulos e capa local em destaque.
pub async fn library_listar_obras_resumo(
    db: Arc<Database>,
    library_manager: Arc<LibraryManager>,
) -> Result<Vec<ObraResumo>, String> {
    let obras = db.listar_obras().await.map_err(|e| e.to_string())?;
    let contagens = db
        .contar_capitulos_por_obra()
        .await
        .map_err(|e| e.to_string())?;
    let ultimas_atualizacoes = db
        .obter_ultima_atualizacao_por_obra()
        .await
        .unwrap_or_default();
    let raiz = library_manager.raiz();

    let mut resumos = Vec::with_capacity(obras.len());
    for obra in obras {
        let total_capitulos = contagens.get(&obra.id.to_string()).copied().unwrap_or(0);
        let ultima_atualizacao = ultimas_atualizacoes
            .get(&obra.id.to_string())
            .copied()
            .map(|dt_cap| dt_cap.max(obra.data_arquivamento))
            .unwrap_or(obra.data_arquivamento)
            .to_rfc3339();
        let cover_path = raiz.join(obra.caminho_relativo.as_str()).join("cover.jpg");
        let capa_local_valida = if cover_path.is_file() {
            let path_clone = cover_path.clone();
            tokio::task::spawn_blocking(move || std::fs::read(&path_clone).ok())
                .await
                .ok()
                .flatten()
                .filter(|b| {
                    b.starts_with(&[0xFF, 0xD8, 0xFF])
                        || b.starts_with(&[0x89, 0x50, 0x4E, 0x47])
                        || b.starts_with(b"GIF8")
                        || (b.len() >= 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP")
                })
                .map(|bytes| {
                    format!(
                        "data:image/jpeg;base64,{}",
                        mam_source_integration::codificar_base64(&bytes)
                    )
                })
        } else {
            None
        };
        let capa_data_url = if capa_local_valida.is_some() {
            capa_local_valida
        } else if total_capitulos > 0 {
            let mut fallback_url = None;
            if let Ok(caps) = db.listar_capitulos_obra(obra.id).await {
                if let Some(primeiro_cap) = caps.first() {
                    let cbz_path = raiz.join(primeiro_cap.caminho_relativo.as_str());
                    if cbz_path.is_file() {
                        let arch = ArchiveManager::nova(db.clone());
                        if let Ok(pag) = arch.ler_pagina(&cbz_path, 0).await {
                            fallback_url = Some(format!(
                                "data:{};base64,{}",
                                pag.mime_type, pag.dados_base64
                            ));
                        }
                    }
                }
            }
            fallback_url
        } else {
            None
        };
        let mut capas_grupo = Vec::new();
        if obra.origem.as_deref() == Some("agrupamento") && total_capitulos > 0 {
            if let Ok(caps) = db.listar_capitulos_obra(obra.id).await {
                let mut pastas_vistas = std::collections::HashSet::new();
                let arch = ArchiveManager::nova(db.clone());
                for cap in &caps {
                    let rel = cap.caminho_relativo.as_str().replace('\\', "/");
                    let pasta_obra = rel
                        .split('/')
                        .take(2)
                        .collect::<Vec<_>>()
                        .join("/");
                    if !pastas_vistas.insert(pasta_obra.clone()) {
                        continue;
                    }
                    let sub_cover = raiz.join(&pasta_obra).join("cover.jpg");
                    let mut img_url: Option<String> = None;
                    if sub_cover.is_file() {
                        if let Some(bytes) = tokio::task::spawn_blocking({
                            let p = sub_cover.clone();
                            move || std::fs::read(&p).ok()
                        })
                        .await
                        .unwrap_or(None)
                        {
                            if bytes.starts_with(&[0xFF, 0xD8, 0xFF])
                                || bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47])
                            {
                                img_url = Some(format!(
                                    "data:image/jpeg;base64,{}",
                                    mam_source_integration::codificar_base64(&bytes)
                                ));
                            }
                        }
                    }
                    if img_url.is_none() {
                        let cbz_path = raiz.join(cap.caminho_relativo.as_str());
                        if cbz_path.is_file() {
                            if let Ok(pag) = arch.ler_pagina(&cbz_path, 0).await {
                                img_url = Some(format!(
                                    "data:{};base64,{}",
                                    pag.mime_type, pag.dados_base64
                                ));
                            }
                        }
                    }
                    if let Some(u) = img_url {
                        capas_grupo.push(u);
                        if capas_grupo.len() >= 2 {
                            break;
                        }
                    }
                }
            }
        }
        resumos.push(ObraResumo {
            obra,
            total_capitulos,
            capa_data_url,
            capas_grupo,
            ultima_atualizacao,
        });
    }
    Ok(resumos)
}

/// Registro visual de um download concluído na biblioteca.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DownloadLogItem {
    pub id: String,
    pub nome: String,
    pub pasta_destino: String,
    pub data_hora: String,
    pub operacao_id: Option<String>,
    pub obra_id: Option<String>,
    pub obra_titulo: Option<String>,
    pub capitulo_id: Option<String>,
    pub caminho_relativo: Option<String>,
}

/// Lista os downloads registrados no histórico do SQLite.
pub async fn source_listar_historico_downloads(
    db: Arc<Database>,
) -> Result<Vec<DownloadLogItem>, String> {
    let rows = db
        .listar_historico_downloads()
        .await
        .map_err(|e| e.to_string())?;

    Ok(rows
        .into_iter()
        .map(|(id, alvo, detalhes, criado_em)| {
            let parsed = detalhes
                .as_deref()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok());
            let nome = parsed
                .as_ref()
                .and_then(|v| v["nome"].as_str())
                .map(|s| s.to_string())
                .or_else(|| alvo.clone())
                .unwrap_or_else(|| "Download".to_string());
            let pasta_destino = parsed
                .as_ref()
                .and_then(|v| v["pasta"].as_str())
                .map(|s| s.to_string())
                .or_else(|| alvo.clone())
                .unwrap_or_default();
            let operacao_id = parsed
                .as_ref()
                .and_then(|v| v["operacao_id"].as_str())
                .map(|s| s.to_string());
            let obra_id = parsed
                .as_ref()
                .and_then(|v| v["obra_id"].as_str())
                .map(|s| s.to_string());
            let obra_titulo = parsed
                .as_ref()
                .and_then(|v| v["obra_titulo"].as_str())
                .map(|s| s.to_string());
            let capitulo_id = parsed
                .as_ref()
                .and_then(|v| v["capitulo_id"].as_str())
                .map(|s| s.to_string());
            let caminho_relativo = parsed
                .as_ref()
                .and_then(|v| v["caminho_relativo"].as_str())
                .map(|s| s.to_string())
                .or(alvo);

            DownloadLogItem {
                id,
                nome,
                pasta_destino,
                data_hora: criado_em,
                operacao_id,
                obra_id,
                obra_titulo,
                capitulo_id,
                caminho_relativo,
            }
        })
        .collect())
}

/// Consulta o status de uma operação de arquivamento.
pub async fn source_status_operacao(
    source_manager: Arc<SourceIntegrationManager>,
    id_operacao: String,
) -> Result<Option<StatusOperacao>, String> {
    source_manager
        .status_operacao(&id_operacao)
        .await
        .map_err(|e| e.to_string())
}

/// Marcador salvo pelo leitor em uma página específica.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MarcadorPagina {
    pub pagina: usize,
    pub nota: String,
}

/// Lê uma página específica de um arquivo CBZ sob demanda, utilizando Cache L1 LRU em memória.
pub async fn reader_obter_pagina(
    archive_manager: Arc<ArchiveManager>,
    library_manager: Arc<LibraryManager>,
    cache: Arc<CachePaginas>,
    caminho_cbz: String,
    indice: usize,
) -> Result<PaginaExtraida, String> {
    let chave_cache = format!("{}#{}", caminho_cbz, indice);
    {
        let mut guard = cache.lock().await;
        if let Some(pagina) = guard.obter(&chave_cache) {
            return Ok(pagina.clone());
        }
    }

    let path = Path::new(&caminho_cbz);
    let caminho_resolvido = if path.is_relative() {
        library_manager.raiz().join(path)
    } else {
        path.to_path_buf()
    };

    let extraida = archive_manager
        .ler_pagina(&caminho_resolvido, indice)
        .await
        .map_err(|e| e.to_string())?;

    {
        let mut guard = cache.lock().await;
        let peso_bytes = extraida.dados_base64.len();
        guard.inserir_com_peso(chave_cache, extraida.clone(), peso_bytes);
    }

    Ok(extraida)
}

/// Salva a última página lida de um capítulo no banco local.
pub async fn reader_salvar_progresso(
    db: Arc<Database>,
    capitulo_id: String,
    pagina: usize,
) -> Result<(), String> {
    let chave = format!("reader:progresso:{}", capitulo_id);
    db.salvar_configuracao(&chave, &pagina.to_string())
        .await
        .map_err(|e| e.to_string())
}

/// Recupera a última página lida de um capítulo (ou 0 se ainda não houver registro).
pub async fn reader_obter_progresso(
    db: Arc<Database>,
    capitulo_id: String,
) -> Result<usize, String> {
    let chave = format!("reader:progresso:{}", capitulo_id);
    let valor = db
        .obter_configuracao(&chave)
        .await
        .map_err(|e| e.to_string())?;
    Ok(valor.and_then(|v| v.parse::<usize>().ok()).unwrap_or(0))
}

/// Alterna o estado de favorito de uma obra ou capítulo e retorna o novo estado.
pub async fn reader_alternar_favorito(
    db: Arc<Database>,
    alvo_id: String,
) -> Result<bool, String> {
    let chave = format!("reader:favorito:{}", alvo_id);
    let atual = db
        .obter_configuracao(&chave)
        .await
        .map_err(|e| e.to_string())?
        .map(|v| v == "true")
        .unwrap_or(false);
    let novo = !atual;
    db.salvar_configuracao(&chave, if novo { "true" } else { "false" })
        .await
        .map_err(|e| e.to_string())?;
    Ok(novo)
}

/// Adiciona um marcador em uma página específica de um capítulo.
pub async fn reader_adicionar_marcador(
    db: Arc<Database>,
    capitulo_id: String,
    pagina: usize,
    nota: String,
) -> Result<(), String> {
    let chave = format!("reader:marcador:{}:{:06}", capitulo_id, pagina);
    db.salvar_configuracao(&chave, &nota)
        .await
        .map_err(|e| e.to_string())
}

/// Remove o marcador de uma página específica do capítulo.
pub async fn reader_remover_marcador(
    db: Arc<Database>,
    capitulo_id: String,
    pagina: usize,
) -> Result<(), String> {
    let chave = format!("reader:marcador:{}:{:06}", capitulo_id, pagina);
    db.remover_configuracao(&chave)
        .await
        .map_err(|e| e.to_string())
}

/// Lista todos os marcadores salvos para um capítulo.
pub async fn reader_listar_marcadores(
    db: Arc<Database>,
    capitulo_id: String,
) -> Result<Vec<MarcadorPagina>, String> {
    let prefixo = format!("reader:marcador:{}:", capitulo_id);
    let itens = db
        .listar_configuracoes_por_prefixo(&prefixo)
        .await
        .map_err(|e| e.to_string())?;

    Ok(itens
        .into_iter()
        .filter_map(|(chave, nota)| {
            chave
                .rsplit(':')
                .next()
                .and_then(|p| p.parse::<usize>().ok())
                .map(|pagina| MarcadorPagina { pagina, nota })
        })
        .collect())
}

/// Marcador de uma obra agrupado por capítulo.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MarcadorObra {
    pub capitulo_id: String,
    pub pagina: usize,
    pub nota: String,
}

/// Lista todos os marcadores de uma obra em uma única consulta SQL.
pub async fn reader_listar_marcadores_obra(
    db: Arc<Database>,
    obra_id: String,
) -> Result<Vec<MarcadorObra>, String> {
    let oid = ObraId::from_string(obra_id);
    let itens = db
        .listar_marcadores_por_obra(oid)
        .await
        .map_err(|e| e.to_string())?;

    Ok(itens
        .into_iter()
        .map(|(capitulo_id, pagina, nota)| MarcadorObra {
            capitulo_id,
            pagina,
            nota,
        })
        .collect())
}

/// Comprime toda a biblioteca atual em um arquivo container `.zip` nomeável para distribuição.
pub async fn transfer_empacotar_container(
    db: Arc<Database>,
    library_manager: Arc<LibraryManager>,
    transfer_manager: Arc<TransferManager>,
    pasta_destino: Option<String>,
    nome_container: String,
) -> Result<mam_transfer::RelatorioContainer, String> {
    let _ = db.checkpoint_truncar().await;
    let raiz = library_manager.raiz();
    let destino = match pasta_destino {
        Some(p) if !p.trim().is_empty() => std::path::PathBuf::from(p.trim()),
        _ => raiz.join("Exports"),
    };
    transfer_manager
        .empacotar_container(raiz, &destino, &nome_container)
        .await
        .map_err(|e| e.to_string())
}

/// Executa cópia integral de uma biblioteca origem para um destino.
pub async fn transfer_copia_integral(
    transfer_manager: Arc<TransferManager>,
    origem: String,
    destino: String,
) -> Result<RelatorioTransferencia, String> {
    transfer_manager
        .copia_integral(Path::new(&origem), Path::new(&destino))
        .await
        .map_err(|e| e.to_string())
}

/// Executa transferência seletiva de caminhos relativos para um destino.
pub async fn transfer_seletiva(
    transfer_manager: Arc<TransferManager>,
    origem: String,
    destino: String,
    caminhos_relativos: Vec<String>,
) -> Result<RelatorioTransferencia, String> {
    transfer_manager
        .transferencia_seletiva(Path::new(&origem), Path::new(&destino), &caminhos_relativos)
        .await
        .map_err(|e| e.to_string())
}

/// Compara duas bibliotecas identificando arquivos ausentes, diferentes e idênticos.
pub async fn sync_comparar_bibliotecas(
    transfer_manager: Arc<TransferManager>,
    origem: String,
    destino: String,
) -> Result<DiferencaBibliotecas, String> {
    transfer_manager
        .comparar_bibliotecas(Path::new(&origem), Path::new(&destino))
        .await
        .map_err(|e| e.to_string())
}

/// Sincroniza duas bibliotecas com controle explícito de sobrescrita.
pub async fn sync_sincronizar_bibliotecas(
    transfer_manager: Arc<TransferManager>,
    origem: String,
    destino: String,
    permitir_sobrescrita: bool,
) -> Result<RelatorioTransferencia, String> {
    transfer_manager
        .sincronizar_bibliotecas(Path::new(&origem), Path::new(&destino), permitir_sobrescrita)
        .await
        .map_err(|e| e.to_string())
}

/// Verifica saúde e provedores do Manga AI Engine.
pub async fn ai_health(
    ai_manager: Arc<AiEngineManager>,
) -> Result<serde_json::Value, String> {
    ai_manager.ping().await.map_err(|e| e.to_string())
}

/// Executa processamento OCR local em uma página sem alterar o CBZ original.
pub async fn ai_processar_pagina(
    ai_manager: Arc<AiEngineManager>,
    caminho_imagem: String,
    idioma_origem: String,
) -> Result<serde_json::Value, String> {
    ai_manager
        .processar_ocr(Path::new(&caminho_imagem), &idioma_origem)
        .await
        .map_err(|e| e.to_string())
}

/// Lista modelos opcionais instalados localmente sem downloads automáticos.
pub async fn ai_listar_modelos(
    ai_manager: Arc<AiEngineManager>,
    diretorios: Vec<String>,
) -> Result<Vec<ModeloInfo>, String> {
    ai_manager
        .listar_modelos(diretorios)
        .await
        .map_err(|e| e.to_string())
}

/// Lista resultados de IA salvos para um capítulo (com estado `nao_revisado` ou `revisado`).
pub async fn ai_listar_resultados_capitulo(
    db: Arc<Database>,
    capitulo_id: String,
) -> Result<Vec<ResultadoIA>, String> {
    let id = CapituloId::from_string(capitulo_id);
    db.listar_resultados_ia_capitulo(id)
        .await
        .map_err(|e| e.to_string())
}

/// Salva ou revisa manualmente um resultado de IA sem alterar o CBZ original.
pub async fn ai_revisar_resultado(
    db: Arc<Database>,
    resultado_id: String,
    resultado_json_revisado: String,
) -> Result<(), String> {
    db.revisar_resultado_ia(&resultado_id, &resultado_json_revisado)
        .await
        .map_err(|e| e.to_string())
}

/// Calcula chave determinística de cache de IA (L3) com hash SHA-256 da imagem e parâmetros do pipeline.
pub fn calcular_chave_cache_ia(
    bytes_imagem: &[u8],
    modelo: &str,
    versao_pipeline: &str,
    idioma_origem: &str,
    idioma_destino: &str,
) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes_imagem);
    hasher.update(b"|");
    hasher.update(modelo.as_bytes());
    hasher.update(b"|");
    hasher.update(versao_pipeline.as_bytes());
    hasher.update(b"|");
    hasher.update(idioma_origem.as_bytes());
    hasher.update(b"|");
    hasher.update(idioma_destino.as_bytes());
    format!("ai:cache:{:x}", hasher.finalize())
}

/// Processa uma página de um CBZ com o Manga AI Engine (com reuso de cache L3 por SHA-256)
/// e persiste em `resultados_ia` (`nao_revisado`), preservando o `.cbz` original intacto.
#[allow(clippy::too_many_arguments)]
pub async fn ai_processar_e_salvar_pagina(
    ai_manager: Arc<AiEngineManager>,
    archive_manager: Arc<ArchiveManager>,
    library_manager: Arc<LibraryManager>,
    cache: Arc<CachePaginas>,
    db: Arc<Database>,
    capitulo_id: String,
    caminho_cbz: String,
    indice: usize,
    idioma_origem: String,
    idioma_destino: String,
    caminho_modelo: Option<String>,
) -> Result<ResultadoIA, String> {
    let pagina = reader_obter_pagina(archive_manager, library_manager, cache, caminho_cbz, indice).await?;
    let bytes = decodificar_base64(&pagina.dados_base64);
    let modelo_chave = caminho_modelo.as_deref().unwrap_or("padrao");
    let chave_cache_ia = calcular_chave_cache_ia(
        &bytes,
        modelo_chave,
        "1.0",
        &idioma_origem,
        &idioma_destino,
    );

    let (provedor, resultado_json) = if let Some(cached_json) = db
        .obter_configuracao(&chave_cache_ia)
        .await
        .map_err(|e| e.to_string())?
    {
        let parsed: serde_json::Value =
            serde_json::from_str(&cached_json).unwrap_or(serde_json::Value::Null);
        let prov = parsed["provedor"]
            .as_str()
            .unwrap_or("cache-ia")
            .to_string();
        (prov, cached_json)
    } else {
        let ext = pagina.nome.rsplit('.').next().unwrap_or("jpg");
        let temp_img =
            std::env::temp_dir().join(format!("mam_ai_page_{}.{}", uuid::Uuid::new_v4(), ext));
        std::fs::write(&temp_img, &bytes).map_err(|e| e.to_string())?;

        let resultado_val = ai_manager
            .processar_pagina(
                &temp_img,
                &idioma_origem,
                &idioma_destino,
                caminho_modelo.as_deref(),
            )
            .await;

        let _ = std::fs::remove_file(&temp_img);
        let resultado = resultado_val.map_err(|e| e.to_string())?;
        let prov = resultado["provedor"]
            .as_str()
            .unwrap_or("cpu-fallback")
            .to_string();
        let json_str = serde_json::to_string(&resultado).map_err(|e| e.to_string())?;
        let _ = db.salvar_configuracao(&chave_cache_ia, &json_str).await;
        (prov, json_str)
    };

    let cap_id = CapituloId::from_string(capitulo_id);
    db.salvar_resultado_ia(
        cap_id,
        indice as i32,
        &provedor,
        "1.0",
        "process_page",
        &resultado_json,
        Some(&idioma_origem),
        Some(&idioma_destino),
    )
    .await
    .map_err(|e| e.to_string())
}

/// Processa todas as páginas de um capítulo inteiro com o Manga AI Engine (reaproveitando cache L3 por SHA-256).
#[allow(clippy::too_many_arguments)]
pub async fn ai_processar_capitulo(
    ai_manager: Arc<AiEngineManager>,
    archive_manager: Arc<ArchiveManager>,
    library_manager: Arc<LibraryManager>,
    cache: Arc<CachePaginas>,
    db: Arc<Database>,
    capitulo_id: String,
    caminho_cbz: String,
    total_paginas: usize,
    idioma_origem: String,
    idioma_destino: String,
    caminho_modelo: Option<String>,
) -> Result<Vec<ResultadoIA>, String> {
    let mut resultados = Vec::with_capacity(total_paginas);
    for indice in 0..total_paginas {
        let res = ai_processar_e_salvar_pagina(
            ai_manager.clone(),
            archive_manager.clone(),
            library_manager.clone(),
            cache.clone(),
            db.clone(),
            capitulo_id.clone(),
            caminho_cbz.clone(),
            indice,
            idioma_origem.clone(),
            idioma_destino.clone(),
            caminho_modelo.clone(),
        )
        .await?;
        resultados.push(res);
    }
    Ok(resultados)
}

fn decodificar_base64(input: &str) -> Vec<u8> {
    let mut saida = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            saida.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    saida
}

/// Lista os extratores modulares disponíveis (MangaDex, MangaFire, Genérico, etc.).
pub async fn source_listar_extratores() -> Result<Vec<ExtratorInfo>, String> {
    Ok(RegistroExtratores::padrao().listar())
}

/// Importa um capítulo usando o extrator modular adequado (URL, HTML ou lista ordenada de URLs).
pub async fn source_importar_extrator(
    db: Arc<Database>,
    library_manager: Arc<LibraryManager>,
    entrada: EntradaImportacao,
) -> Result<ResultadoImportacao, String> {
    RegistroExtratores::padrao()
        .importar_capitulo(&db, library_manager.raiz(), &entrada)
        .await
        .map_err(|e| e.to_string())
}

/// Exclui um capítulo arquivado do catálogo (e opcionalmente o arquivo `.cbz` se não houver outra referência).
pub async fn library_excluir_capitulo(
    db: Arc<Database>,
    library_manager: Arc<LibraryManager>,
    capitulo_id: String,
    remover_arquivo: bool,
) -> Result<(), String> {
    let id = CapituloId::from_string(capitulo_id);
    let cap_info = db.obter_capitulo_por_id(id).await.map_err(|e| e.to_string())?;
    let caminho_orfao = db.excluir_capitulo(id).await.map_err(|e| e.to_string())?;
    if remover_arquivo {
        if let Some(ref rel) = caminho_orfao {
            let abs = library_manager.raiz().join(rel);
            if abs.exists() {
                let _ = std::fs::remove_file(abs);
            }
        }
    }
    if let Some(cap) = cap_info {
        let pasta = std::path::Path::new(cap.caminho_relativo.as_str())
            .parent()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|| cap.caminho_relativo.as_str().to_string());
        let titulo_cap = cap
            .titulo_original
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .map(|t| format!("Cap. {} — {}", cap.numero, t))
            .unwrap_or_else(|| format!("Cap. {}", cap.numero));
        let detalhes = serde_json::json!({
            "nome": titulo_cap,
            "pasta": pasta,
            "caminho_relativo": cap.caminho_relativo.as_str(),
        })
        .to_string();
        let _ = db
            .registrar_operacao(
                "exclusao".to_string(),
                Some(cap.caminho_relativo.as_str().to_string()),
                Some(detalhes),
                None,
            )
            .await;
    }
    Ok(())
}

/// Agrupa/mescla múltiplas obras selecionadas em uma obra destino (existente ou recém-criada).
pub async fn library_agrupar_obras(
    db: Arc<Database>,
    library_manager: Arc<LibraryManager>,
    obras_ids: Vec<String>,
    titulo_destino: String,
    obra_destino_id: Option<String>,
) -> Result<Obra, String> {
    if obras_ids.is_empty() {
        return Err("Selecione ao menos uma obra para agrupar.".to_string());
    }
    let titulo_limpo = titulo_destino.trim();
    let todas = db.listar_obras().await.map_err(|e| e.to_string())?;

    let destino = if let Some(id_dest) = obra_destino_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        todas
            .into_iter()
            .find(|o| o.id.to_string() == id_dest)
            .ok_or_else(|| "Obra destino não encontrada.".to_string())?
    } else {
        if titulo_limpo.is_empty() {
            return Err("Informe o nome do agrupamento ou escolha uma obra destino.".to_string());
        }
        if let Some(existente) = todas.into_iter().find(|o| o.titulo.eq_ignore_ascii_case(titulo_limpo)) {
            existente
        } else {
            let slug = mam_source_integration::sanitizar_nome(titulo_limpo);
            let caminho_rel = format!("Manga/{}", slug);
            library_manager
                .criar_obra(titulo_limpo.to_string(), caminho_rel, Some("agrupamento".to_string()))
                .await
                .map_err(|e| e.to_string())?
        }
    };

    let destino_cover = library_manager.raiz().join(destino.caminho_relativo.as_str()).join("cover.jpg");
    for orig_id_str in obras_ids {
        if orig_id_str == destino.id.to_string() {
            continue;
        }
        let orig_id = ObraId::from_string(orig_id_str);
        if let Ok(Some(orig_obra)) = db.buscar_obra_por_id(orig_id).await {
            if !destino_cover.exists() {
                let orig_cover = library_manager
                    .raiz()
                    .join(orig_obra.caminho_relativo.as_str())
                    .join("cover.jpg");
                if orig_cover.is_file() {
                    if let Some(pai) = destino_cover.parent() {
                        let _ = std::fs::create_dir_all(pai);
                    }
                    let _ = std::fs::copy(&orig_cover, &destino_cover);
                }
            }
        }
        db.mover_conteudo_obra(orig_id, destino.id)
            .await
            .map_err(|e| e.to_string())?;
    }

    Ok(destino)
}

/// Exclui uma obra inteira da biblioteca (banco e pasta local) e registra no log de exclusões.
pub async fn library_excluir_obra(
    db: Arc<Database>,
    library_manager: Arc<LibraryManager>,
    obra_id: String,
    remover_arquivos: bool,
) -> Result<(), String> {
    let id = ObraId::from_string(obra_id);
    let info = db.excluir_obra(id).await.map_err(|e| e.to_string())?;
    if let Some((titulo, caminho_rel)) = info {
        if remover_arquivos && !caminho_rel.trim().is_empty() {
            let abs = library_manager.raiz().join(&caminho_rel);
            if abs.exists() {
                let _ = std::fs::remove_dir_all(abs);
            }
        }
        let detalhes = serde_json::json!({
            "nome": format!("Obra: {}", titulo),
            "pasta": caminho_rel,
            "caminho_relativo": caminho_rel,
        })
        .to_string();
        let _ = db
            .registrar_operacao("exclusao".to_string(), Some(caminho_rel), Some(detalhes), None)
            .await;
    }
    Ok(())
}

/// Cria um volume com número de ordem e nome, vinculando os capítulos selecionados a ele.
pub async fn library_criar_volume_com_capitulos(
    db: Arc<Database>,
    library_manager: Arc<LibraryManager>,
    obra_id: String,
    numero: i32,
    titulo: Option<String>,
    capitulo_ids: Vec<String>,
) -> Result<Volume, String> {
    let id_obra = ObraId::from_string(obra_id);
    let detalhes = library_manager
        .obter_detalhes_obra(id_obra)
        .await
        .map_err(|e| e.to_string())?;
    let caminho_rel = format!(
        "{}/Vol_{:03}",
        detalhes.obra.caminho_relativo.as_str().trim_end_matches('/'),
        numero.max(0)
    );
    let vol = library_manager
        .criar_volume(id_obra, numero, titulo, caminho_rel)
        .await
        .map_err(|e| e.to_string())?;
    let ids: Vec<CapituloId> = capitulo_ids
        .into_iter()
        .map(CapituloId::from_string)
        .collect();
    if !ids.is_empty() {
        db.vincular_capitulos_volume(Some(vol.id), &ids)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(vol)
}

/// Renomeia um volume (nome e número de ordem) e registra no log de renomeações.
pub async fn library_renomear_volume(
    db: Arc<Database>,
    volume_id: String,
    numero: i32,
    titulo: Option<String>,
) -> Result<(), String> {
    db.atualizar_volume(mam_core::VolumeId::from_string(volume_id), numero, titulo.clone())
        .await
        .map_err(|e| e.to_string())?;
    let nome = match titulo.as_deref().filter(|t| !t.trim().is_empty()) {
        Some(t) => format!("Volume {} — {}", numero, t),
        None => format!("Volume {}", numero),
    };
    let detalhes = serde_json::json!({ "nome": nome, "pasta": "Volume" }).to_string();
    let _ = db
        .registrar_operacao("renomeacao".to_string(), None, Some(detalhes), None)
        .await;
    Ok(())
}

/// Exclui um volume da biblioteca (desvinculando seus capítulos sem remover os arquivos) e registra no log.
pub async fn library_excluir_volume(
    db: Arc<Database>,
    volume_id: String,
) -> Result<(), String> {
    let info = db
        .excluir_volume(mam_core::VolumeId::from_string(volume_id))
        .await
        .map_err(|e| e.to_string())?;
    if let Some((numero, titulo)) = info {
        let nome = match titulo.as_deref().filter(|t| !t.trim().is_empty()) {
            Some(t) => format!("Volume {} — {}", numero, t),
            None => format!("Volume {}", numero),
        };
        let detalhes = serde_json::json!({ "nome": nome, "pasta": "Volume" }).to_string();
        let _ = db
            .registrar_operacao("exclusao".to_string(), None, Some(detalhes), None)
            .await;
    }
    Ok(())
}

/// Renomeia o título de um capítulo baixado e registra no log de renomeações.
pub async fn library_renomear_capitulo(
    db: Arc<Database>,
    capitulo_id: String,
    novo_titulo: Option<String>,
) -> Result<(), String> {
    let id = CapituloId::from_string(capitulo_id);
    let cap_info = db.obter_capitulo_por_id(id).await.map_err(|e| e.to_string())?;
    db.renomear_capitulo(id, novo_titulo.clone())
        .await
        .map_err(|e| e.to_string())?;
    if let Some(cap) = cap_info {
        let pasta = std::path::Path::new(cap.caminho_relativo.as_str())
            .parent()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|| cap.caminho_relativo.as_str().to_string());
        let nome = match novo_titulo.as_deref().filter(|t| !t.trim().is_empty()) {
            Some(t) => format!("Cap. {} → {}", cap.numero, t),
            None => format!("Cap. {} (título removido)", cap.numero),
        };
        let detalhes = serde_json::json!({
            "nome": nome,
            "pasta": pasta,
            "caminho_relativo": cap.caminho_relativo.as_str(),
        })
        .to_string();
        let _ = db
            .registrar_operacao(
                "renomeacao".to_string(),
                Some(cap.caminho_relativo.as_str().to_string()),
                Some(detalhes),
                None,
            )
            .await;
    }
    Ok(())
}

fn map_historico_rows(
    rows: Vec<(String, Option<String>, Option<String>, String)>,
    fallback_nome: &str,
) -> Vec<DownloadLogItem> {
    rows.into_iter()
        .map(|(id, alvo, detalhes, criado_em)| {
            let parsed = detalhes
                .as_deref()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok());
            let nome = parsed
                .as_ref()
                .and_then(|v| v["nome"].as_str())
                .map(|s| s.to_string())
                .or_else(|| alvo.clone())
                .unwrap_or_else(|| fallback_nome.to_string());
            let pasta_destino = parsed
                .as_ref()
                .and_then(|v| v["pasta"].as_str())
                .map(|s| s.to_string())
                .or_else(|| alvo.clone())
                .unwrap_or_default();
            DownloadLogItem {
                id,
                nome,
                pasta_destino,
                data_hora: criado_em,
                operacao_id: None,
                obra_id: None,
                obra_titulo: None,
                capitulo_id: None,
                caminho_relativo: alvo,
            }
        })
        .collect()
}

/// Lista os registros de exclusão no histórico do SQLite.
pub async fn library_listar_historico_exclusoes(
    db: Arc<Database>,
) -> Result<Vec<DownloadLogItem>, String> {
    let rows = db
        .listar_historico_exclusoes()
        .await
        .map_err(|e| e.to_string())?;
    Ok(map_historico_rows(rows, "Exclusão"))
}

/// Lista os registros de renomeação no histórico do SQLite.
pub async fn library_listar_historico_renomeacoes(
    db: Arc<Database>,
) -> Result<Vec<DownloadLogItem>, String> {
    let rows = db
        .listar_historico_renomeacoes()
        .await
        .map_err(|e| e.to_string())?;
    Ok(map_historico_rows(rows, "Renomeação"))
}

/// Limpa o histórico de operações no SQLite (de um tipo específico ou todos).
pub async fn library_limpar_historico_logs(
    db: Arc<Database>,
    tipo: Option<String>,
) -> Result<(), String> {
    db.limpar_historico(tipo.as_deref())
        .await
        .map_err(|e| e.to_string())
}

/// Marca ou desmarca um capítulo como lido na biblioteca.
pub async fn reader_marcar_lido(
    db: Arc<Database>,
    capitulo_id: String,
    lido: bool,
) -> Result<(), String> {
    let chave = format!("reader:lido:{}", capitulo_id);
    db.salvar_configuracao(&chave, if lido { "true" } else { "false" })
        .await
        .map_err(|e| e.to_string())
}

/// Lista os IDs de capítulos marcados como lidos.
pub async fn reader_listar_lidos(db: Arc<Database>) -> Result<Vec<String>, String> {
    let itens = db
        .listar_configuracoes_por_prefixo("reader:lido:")
        .await
        .map_err(|e| e.to_string())?;
    Ok(itens
        .into_iter()
        .filter(|(_, v)| v == "true")
        .filter_map(|(k, _)| k.strip_prefix("reader:lido:").map(|s| s.to_string()))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs;
    use uuid::Uuid;

    #[test]
    fn it_works() {
        assert_eq!(2 + 2, 4);
    }

    #[tokio::test]
    async fn portabilidade_entre_unidades_ou_diretorios_distintos() {
        let base = env::temp_dir().join(format!("mam_test_portabilidade_{}", Uuid::new_v4()));
        let ssd_pc_a = base.join("PC_A_Unidade_D");
        let ssd_pc_b = base.join("PC_B_Unidade_E_Outro_Caminho");
        let imgs_tmp = base.join("imgs_origem");

        fs::create_dir_all(ssd_pc_a.join("System")).unwrap();
        fs::create_dir_all(ssd_pc_a.join("Manga/Obra Portatil")).unwrap();
        fs::create_dir_all(&imgs_tmp).unwrap();
        fs::write(imgs_tmp.join("001.jpg"), b"FAKEJPGDATA").unwrap();

        // 1. Cria biblioteca, CBZ, obra, capítulo e progresso no "PC A"
        let db_a = Arc::new(
            Database::abrir(ssd_pc_a.join("System/database.db"), ssd_pc_a.clone())
                .await
                .expect("abrir db no PC A"),
        );
        let lib_a = Arc::new(LibraryManager::nova(db_a.clone(), ssd_pc_a.clone()));
        let arch_a = Arc::new(ArchiveManager::nova(db_a.clone()));

        let rel_obra = "Manga/Obra Portatil".to_string();
        let rel_cap = "Manga/Obra Portatil/Cap 001.cbz".to_string();

        arch_a
            .criar_cbz_de_imagens(&imgs_tmp, &ssd_pc_a.join(&rel_cap))
            .await
            .expect("criar cbz no PC A");

        let obra = lib_a
            .criar_obra("Obra Portátil".to_string(), rel_obra.clone(), None)
            .await
            .expect("criar obra");

        let cap = lib_a
            .registrar_capitulo(obra.id, None, 1, None, rel_cap.clone(), 1)
            .await
            .expect("registrar capitulo");

        reader_salvar_progresso(db_a.clone(), cap.id.to_string(), 0)
            .await
            .expect("salvar progresso");

        // Fecha instâncias do PC A antes de mover o SSD
        drop(arch_a);
        drop(lib_a);
        drop(db_a);

        // 2. Simula desconectar o SSD do PC A e montar em outro caminho no PC B
        fs::rename(&ssd_pc_a, &ssd_pc_b).expect("mover biblioteca para novo caminho");

        // 3. Abre tudo a partir do novo caminho no PC B
        let db_b = Arc::new(
            Database::abrir(ssd_pc_b.join("System/database.db"), ssd_pc_b.clone())
                .await
                .expect("abrir db no PC B"),
        );
        let lib_b = Arc::new(LibraryManager::nova(db_b.clone(), ssd_pc_b.clone()));
        let arch_b = Arc::new(ArchiveManager::nova(db_b.clone()));

        let detalhes = library_obter_detalhes_obra(lib_b.clone(), obra.id.to_string())
            .await
            .expect("ler detalhes da obra no PC B");
        assert_eq!(detalhes.obra.caminho_relativo.as_str(), rel_obra);
        assert_eq!(detalhes.capitulos_avulsos.len(), 1);

        let caminho_cap_rel = detalhes.capitulos_avulsos[0].caminho_relativo.as_str().to_string();
        assert_eq!(caminho_cap_rel, rel_cap);

        let cache_b = Arc::new(tokio::sync::Mutex::new(CacheL1Lru::nova(16)));
        let pagina = reader_obter_pagina(arch_b.clone(), lib_b.clone(), cache_b.clone(), caminho_cap_rel.clone(), 0)
            .await
            .expect("ler pagina do CBZ no PC B usando caminho relativo");
        assert_eq!(pagina.nome, "001.jpg");
        assert_eq!(pagina.total_paginas, 1);

        // Remove o arquivo do disco para provar que a 2ª leitura vem do Cache L1 LRU
        let _ = fs::remove_file(ssd_pc_b.join(&caminho_cap_rel));
        let pagina_cache = reader_obter_pagina(arch_b, lib_b, cache_b, caminho_cap_rel, 0)
            .await
            .expect("ler pagina do cache L1 LRU");
        assert_eq!(pagina_cache.nome, "001.jpg");

        let progresso = reader_obter_progresso(db_b.clone(), cap.id.to_string())
            .await
            .expect("recuperar progresso no PC B");
        assert_eq!(progresso, 0);

        let bytes_decodificados = decodificar_base64(&pagina_cache.dados_base64);
        assert_eq!(bytes_decodificados, b"FAKEJPGDATA");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn cache_ia_deterministico_e_invalida_por_parametros() {
        let k1 = calcular_chave_cache_ia(b"img1", "modelo-a", "1.0", "ja", "pt-BR");
        let k2 = calcular_chave_cache_ia(b"img1", "modelo-a", "1.0", "ja", "pt-BR");
        let k_idioma = calcular_chave_cache_ia(b"img1", "modelo-a", "1.0", "ja", "en");
        let k_img = calcular_chave_cache_ia(b"img2", "modelo-a", "1.0", "ja", "pt-BR");
        assert_eq!(k1, k2);
        assert_ne!(k1, k_idioma);
        assert_ne!(k1, k_img);
    }
}
