use std::sync::{Arc, OnceLock};
use std::path::PathBuf;

use tauri::{Emitter, Manager};

use mam_database::Database;
use mam_chapter::ChapterManager;
use mam_archive::{ArchiveManager, PaginaExtraida};
use mam_interface::{db_health as if_db_health, db_list_obras as if_db_list_obras};
use mam_interface::{chapter_detectar as if_chapter_detectar, chapter_listar_por_obra as if_chapter_listar_por_obra};
use mam_interface::{library_raiz as if_library_raiz, library_criar_obra as if_library_criar_obra, library_listar_obras as if_library_listar_obras, library_obter_detalhes_obra as if_library_obter_detalhes_obra, library_criar_volume as if_library_criar_volume, library_atualizar_metadados as if_library_atualizar_metadados, library_importar_arquivo_local as if_library_importar_arquivo_local, system_listar_diretorio as if_system_listar_diretorio, system_selecionar_arquivo_local as if_system_selecionar_arquivo_local, ListagemDiretorio};
use mam_database::models::{Obra, ResultadoIA, Volume};
use mam_library::{DetalhesObra, LibraryManager};
use mam_interface::{archive_criar_cbz as if_archive_criar_cbz, archive_ler_cbz as if_archive_ler_cbz, archive_validar_cbz as if_archive_validar_cbz};
use mam_interface::{source_listar_fontes as if_source_listar_fontes, source_buscar_obras as if_source_buscar_obras};
use mam_interface::{source_listar_capitulos as if_source_listar_capitulos, source_verificar_duplicatas as if_source_verificar_duplicatas};
use mam_interface::{
    source_arquivar_capitulos as if_source_arquivar_capitulos,
    source_iniciar_arquivamento as if_source_iniciar_arquivamento,
    source_listar_operacoes as if_source_listar_operacoes,
    source_status_operacao as if_source_status_operacao,
};
use mam_interface::{
    MarcadorObra,
    MarcadorPagina,
    reader_obter_pagina as if_reader_obter_pagina,
    reader_salvar_progresso as if_reader_salvar_progresso,
    reader_obter_progresso as if_reader_obter_progresso,
    reader_alternar_favorito as if_reader_alternar_favorito,
    reader_adicionar_marcador as if_reader_adicionar_marcador,
    reader_listar_marcadores as if_reader_listar_marcadores,
    reader_listar_marcadores_obra as if_reader_listar_marcadores_obra,
    transfer_copia_integral as if_transfer_copia_integral,
    transfer_seletiva as if_transfer_seletiva,
    transfer_empacotar_container as if_transfer_empacotar_container,
    sync_comparar_bibliotecas as if_sync_comparar_bibliotecas,
    sync_sincronizar_bibliotecas as if_sync_sincronizar_bibliotecas,
    ai_health as if_ai_health,
    ai_processar_pagina as if_ai_processar_pagina,
    ai_listar_modelos as if_ai_listar_modelos,
    ai_listar_resultados_capitulo as if_ai_listar_resultados_capitulo,
    ai_revisar_resultado as if_ai_revisar_resultado,
    ai_processar_e_salvar_pagina as if_ai_processar_e_salvar_pagina,
    ai_processar_capitulo as if_ai_processar_capitulo,
    CachePaginas,
    source_listar_extratores as if_source_listar_extratores,
    source_importar_extrator as if_source_importar_extrator,
    library_excluir_capitulo as if_library_excluir_capitulo,
    reader_marcar_lido as if_reader_marcar_lido,
    reader_listar_lidos as if_reader_listar_lidos,
    DownloadLogItem,
    ObraResumo,
    library_listar_obras_resumo as if_library_listar_obras_resumo,
    source_listar_historico_downloads as if_source_listar_historico_downloads,
    source_obter_capa as if_source_obter_capa,
};
use mam_source_integration::extractors::{EntradaImportacao, ExtratorInfo, ResultadoImportacao};
use mam_storage::CacheL1Lru;
use mam_ai_engine::{AiEngineManager, ModeloInfo};
use mam_transfer::{DiferencaBibliotecas, RelatorioContainer, RelatorioTransferencia, TransferManager};
use mam_source_integration::SourceIntegrationManager;
use mam_source_integration::mangadex::MangaDexFonte;
use mam_source_integration::{FonteInfo, ObraBuscaResultado, CapituloBuscaResultado, StatusOperacao};

#[tauri::command]
fn health_check() -> String {
    "ok".to_string()
}

#[tauri::command]
async fn db_health() -> String {
    if_db_health().await
}

#[tauri::command]
async fn db_list_obras(db: tauri::State<'_, Arc<Database>>) -> Result<Vec<String>, String> {
    if_db_list_obras(db.inner().clone()).await
}

#[tauri::command]
async fn chapter_detectar(
    chapter_manager: tauri::State<'_, Arc<ChapterManager>>,
) -> Result<Vec<String>, String> {
    if_chapter_detectar(chapter_manager.inner().clone()).await
}

#[tauri::command]
async fn chapter_listar_por_obra(
    db: tauri::State<'_, Arc<Database>>,
    obra_titulo: String,
) -> Result<Vec<String>, String> {
    if_chapter_listar_por_obra(db.inner().clone(), obra_titulo).await
}

#[tauri::command]
async fn library_raiz(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
) -> Result<String, String> {
    if_library_raiz(library_manager.inner().clone()).await
}

#[tauri::command]
async fn library_criar_obra(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    titulo: String,
    caminho_relativo: String,
    origem: Option<String>,
) -> Result<Obra, String> {
    if_library_criar_obra(library_manager.inner().clone(), titulo, caminho_relativo, origem).await
}

#[tauri::command]
async fn library_listar_obras(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
) -> Result<Vec<Obra>, String> {
    if_library_listar_obras(library_manager.inner().clone()).await
}

#[tauri::command]
async fn library_obter_detalhes_obra(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    obra_id: String,
) -> Result<DetalhesObra, String> {
    if_library_obter_detalhes_obra(library_manager.inner().clone(), obra_id).await
}

#[tauri::command]
async fn library_criar_volume(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    obra_id: String,
    numero: i32,
    titulo: Option<String>,
    caminho_relativo: String,
) -> Result<Volume, String> {
    if_library_criar_volume(library_manager.inner().clone(), obra_id, numero, titulo, caminho_relativo).await
}

#[tauri::command]
async fn library_atualizar_metadados(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    obra_id: String,
    metadados_json: String,
) -> Result<(), String> {
    if_library_atualizar_metadados(library_manager.inner().clone(), obra_id, metadados_json).await
}

#[tauri::command]
async fn archive_criar_cbz(
    archive_manager: tauri::State<'_, Arc<ArchiveManager>>,
    imagens_dir: String,
    caminho_destino: String,
) -> Result<String, String> {
    if_archive_criar_cbz(archive_manager.inner().clone(), imagens_dir, caminho_destino).await
}

#[tauri::command]
async fn archive_ler_cbz(
    archive_manager: tauri::State<'_, Arc<ArchiveManager>>,
    caminho_cbz: String,
) -> Result<String, String> {
    if_archive_ler_cbz(archive_manager.inner().clone(), caminho_cbz).await
}

#[tauri::command]
async fn archive_validar_cbz(
    archive_manager: tauri::State<'_, Arc<ArchiveManager>>,
    caminho_cbz: String,
) -> Result<bool, String> {
    if_archive_validar_cbz(archive_manager.inner().clone(), caminho_cbz).await
}

#[tauri::command]
async fn library_importar_arquivo_local(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    chapter_manager: tauri::State<'_, Arc<ChapterManager>>,
    archive_manager: tauri::State<'_, Arc<ArchiveManager>>,
    caminho_arquivo: String,
    obra_titulo: Option<String>,
    numero_capitulo: Option<i32>,
) -> Result<String, String> {
    if_library_importar_arquivo_local(
        library_manager.inner().clone(),
        chapter_manager.inner().clone(),
        archive_manager.inner().clone(),
        caminho_arquivo,
        obra_titulo,
        numero_capitulo,
    )
    .await
}

#[tauri::command]
async fn system_listar_diretorio(caminho: Option<String>) -> Result<ListagemDiretorio, String> {
    if_system_listar_diretorio(caminho).await
}

#[tauri::command]
async fn system_selecionar_arquivo_local() -> Result<Option<String>, String> {
    if_system_selecionar_arquivo_local().await
}

#[tauri::command]
async fn source_listar_fontes(
    source_manager: tauri::State<'_, Arc<SourceIntegrationManager>>,
) -> Result<Vec<FonteInfo>, String> {
    if_source_listar_fontes(source_manager.inner().clone()).await
}

#[tauri::command]
async fn source_buscar_obras(
    source_manager: tauri::State<'_, Arc<SourceIntegrationManager>>,
    consulta: String,
) -> Result<Vec<ObraBuscaResultado>, String> {
    if_source_buscar_obras(source_manager.inner().clone(), consulta).await
}

#[tauri::command]
async fn source_listar_capitulos(
    source_manager: tauri::State<'_, Arc<SourceIntegrationManager>>,
    fonte_id: String,
    obra_id_fonte: String,
) -> Result<Vec<CapituloBuscaResultado>, String> {
    if fonte_id != "mangadex" {
        return mam_interface::source_listar_capitulos_por_conector(
            source_manager.inner().clone(),
            fonte_id,
            obra_id_fonte,
        )
        .await;
    }
    if_source_listar_capitulos(source_manager.inner().clone(), fonte_id, obra_id_fonte).await
}

#[tauri::command]
async fn source_buscar_obras_por_conector(
    source_manager: tauri::State<'_, Arc<SourceIntegrationManager>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    conector_id: String,
    consulta: String,
) -> Result<Vec<ObraBuscaResultado>, String> {
    mam_interface::source_buscar_obras_por_conector(
        source_manager.inner().clone(),
        library_manager.inner().clone(),
        conector_id,
        consulta,
    )
    .await
}

#[tauri::command]
async fn source_listar_conectores(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
) -> Result<mam_source_integration::connectors::CatalogoConectores, String> {
    mam_interface::source_listar_conectores(library_manager.inner().clone()).await
}

#[tauri::command]
async fn source_definir_conector_habilitado(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    conector_id: String,
    habilitado: bool,
) -> Result<mam_source_integration::connectors::CatalogoConectores, String> {
    mam_interface::source_definir_conector_habilitado(
        library_manager.inner().clone(),
        conector_id,
        habilitado,
    )
    .await
}

#[tauri::command]
async fn source_saude_fontes(
) -> Result<Vec<mam_source_integration::health_monitor::SourceHealthMetrics>, String> {
    mam_interface::source_saude_fontes().await
}

#[tauri::command]
async fn source_pesquisa_federada(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    consulta: String,
    idioma_preferido: Option<String>,
    usar_ai: Option<bool>,
) -> Result<mam_interface::FederatedDiscoveryResponse, String> {
    mam_interface::source_pesquisa_federada(
        library_manager.inner().clone(),
        consulta,
        idioma_preferido,
        usar_ai.unwrap_or(true),
    )
    .await
}

#[tauri::command]
async fn system_otimizar_espaco(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    ai_manager: tauri::State<'_, Arc<AiEngineManager>>,
) -> Result<mam_interface::RelatorioOtimizacaoEspaco, String> {
    mam_interface::system_otimizar_espaco(
        library_manager.inner().clone(),
        ai_manager.inner().clone(),
    )
    .await
}

#[tauri::command]
async fn source_verificar_atualizacao_conectores(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    manifest_url: Option<String>,
) -> Result<mam_source_integration::connectors::StatusAtualizacaoConectores, String> {
    mam_interface::source_verificar_atualizacao_conectores(
        library_manager.inner().clone(),
        manifest_url,
    )
    .await
}

#[tauri::command]
async fn source_atualizar_conectores_remoto(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    manifest_url: Option<String>,
) -> Result<mam_source_integration::connectors::CatalogoConectores, String> {
    mam_interface::source_atualizar_conectores_remoto(library_manager.inner().clone(), manifest_url)
        .await
}

#[tauri::command]
async fn source_importar_conector_json(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    conteudo_json: String,
) -> Result<mam_source_integration::connectors::CatalogoConectores, String> {
    mam_interface::source_importar_conector_json(library_manager.inner().clone(), conteudo_json)
        .await
}

#[tauri::command]
async fn source_verificar_duplicatas(
    source_manager: tauri::State<'_, Arc<SourceIntegrationManager>>,
    caminho_relativo: String,
) -> Result<bool, String> {
    if_source_verificar_duplicatas(source_manager.inner().clone(), caminho_relativo).await
}

#[tauri::command]
async fn source_arquivar_capitulos(
    source_manager: tauri::State<'_, Arc<SourceIntegrationManager>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    obra_titulo: String,
    capitulos: Vec<CapituloBuscaResultado>,
    capa_url: Option<String>,
) -> Result<String, String> {
    if_source_arquivar_capitulos(
        source_manager.inner().clone(),
        library_manager.inner().clone(),
        obra_titulo,
        capitulos,
        capa_url,
    )
    .await
}

#[tauri::command]
async fn source_iniciar_arquivamento(
    source_manager: tauri::State<'_, Arc<SourceIntegrationManager>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    obra_titulo: String,
    capitulos: Vec<CapituloBuscaResultado>,
    capa_url: Option<String>,
) -> Result<String, String> {
    if_source_iniciar_arquivamento(
        source_manager.inner().clone(),
        library_manager.inner().clone(),
        obra_titulo,
        capitulos,
        capa_url,
    )
    .await
}

#[tauri::command]
async fn source_listar_operacoes(
    source_manager: tauri::State<'_, Arc<SourceIntegrationManager>>,
) -> Result<Vec<StatusOperacao>, String> {
    if_source_listar_operacoes(source_manager.inner().clone()).await
}

#[tauri::command]
async fn source_pausar_operacao(
    source_manager: tauri::State<'_, Arc<SourceIntegrationManager>>,
    id_operacao: String,
) -> Result<(), String> {
    mam_interface::source_pausar_operacao(source_manager.inner().clone(), id_operacao).await
}

#[tauri::command]
async fn source_retomar_operacao(
    source_manager: tauri::State<'_, Arc<SourceIntegrationManager>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    id_operacao: String,
) -> Result<(), String> {
    mam_interface::source_retomar_operacao(
        source_manager.inner().clone(),
        library_manager.inner().clone(),
        id_operacao,
    )
    .await
}

#[tauri::command]
async fn source_cancelar_operacao(
    source_manager: tauri::State<'_, Arc<SourceIntegrationManager>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    id_operacao: String,
) -> Result<(), String> {
    mam_interface::source_cancelar_operacao(
        source_manager.inner().clone(),
        library_manager.inner().clone(),
        id_operacao,
    )
    .await
}

#[tauri::command]
async fn source_limpar_operacoes_finalizadas(
    source_manager: tauri::State<'_, Arc<SourceIntegrationManager>>,
) -> Result<usize, String> {
    Ok(mam_interface::source_limpar_operacoes_finalizadas(
        source_manager.inner().clone(),
    )
    .await)
}

#[tauri::command]
async fn bridge_obter_info(
    bridge: tauri::State<'_, Arc<mam_interface::bridge::BridgeState>>,
) -> Result<mam_interface::bridge::BridgeInfo, String> {
    Ok(bridge.info().await)
}

#[tauri::command]
async fn bridge_rotacionar_token(
    bridge: tauri::State<'_, Arc<mam_interface::bridge::BridgeState>>,
) -> Result<mam_interface::bridge::BridgeInfo, String> {
    bridge.rotacionar_token().await
}

#[tauri::command]
async fn source_obter_capa(url: String) -> Result<String, String> {
    if_source_obter_capa(url).await
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct CapturaJanelaAssistida {
    url: String,
    html: String,
    urls_imagens: Vec<String>,
    #[serde(default)]
    xhr_endpoints: Vec<String>,
}

#[derive(Default)]
struct SessaoJanelaAssistidaState {
    url_obra: Option<String>,
    html_obra: Option<String>,
}

fn sessao_janela_assistida() -> &'static tokio::sync::Mutex<SessaoJanelaAssistidaState> {
    static SESSAO: OnceLock<tokio::sync::Mutex<SessaoJanelaAssistidaState>> = OnceLock::new();
    SESSAO.get_or_init(|| tokio::sync::Mutex::new(SessaoJanelaAssistidaState::default()))
}

fn eh_pagina_desafio_humano(html: &str) -> bool {
    let lower = html.to_lowercase();
    lower.contains("just a moment...")
        || lower.contains("cf-challenge")
        || lower.contains("cf-turnstile")
        || lower.contains("verify you are human")
        || lower.contains("g-recaptcha")
        || lower.contains("hcaptcha.com/1/api.js")
}

fn mesmo_host(a: &str, b: &str) -> bool {
    let host = |u: &str| {
        u.split("://")
            .nth(1)
            .unwrap_or(u)
            .split('/')
            .next()
            .unwrap_or("")
            .trim_start_matches("www.")
            .to_lowercase()
    };
    let ha = host(a);
    let hb = host(b);
    !ha.is_empty() && ha == hb
}

static RECEPTOR_ENSINO_ASSISTIDO: std::sync::OnceLock<(u16, String)> = std::sync::OnceLock::new();

#[derive(serde::Deserialize)]
struct PayloadEnsinoAssistido {
    nonce: String,
    url_obra: String,
    url_capitulo: String,
    #[serde(default)]
    passos: Vec<mam_source_integration::connectors::PassoDescoberta>,
    #[serde(default)]
    html_capitulo: Option<String>,
}

fn garantir_receptor_ensino_assistido(app: tauri::AppHandle) -> (u16, String) {
    RECEPTOR_ENSINO_ASSISTIDO
        .get_or_init(|| {
            use std::io::{Read, Write};
            use std::net::TcpListener;
            use std::time::{SystemTime, UNIX_EPOCH};

            let listener = TcpListener::bind("127.0.0.1:0").expect("bind receptor ensino");
            let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
            let nonce = format!(
                "mam-teach-{}",
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(1)
            );
            let nonce_clone = nonce.clone();

            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let app_ref = app.clone();
                    let expected_nonce = nonce_clone.clone();
                    std::thread::spawn(move || {
                        let mut stream = stream;
                        let mut buf = Vec::new();
                        let mut tmp = [0u8; 8192];
                        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(3)));
                        while let Ok(n) = stream.read(&mut tmp) {
                            if n == 0 {
                                break;
                            }
                            buf.extend_from_slice(&tmp[..n]);
                            if let Some(hdr_end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                                let headers = String::from_utf8_lossy(&buf[..hdr_end]);
                                if headers.starts_with("OPTIONS ") {
                                    let _ = stream.write_all(
                                        b"HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: 0\r\n\r\n",
                                    );
                                    return;
                                }
                                let content_len = headers
                                    .lines()
                                    .find_map(|l| {
                                        let (k, v) = l.split_once(':')?;
                                        if k.trim().eq_ignore_ascii_case("content-length") {
                                            v.trim().parse::<usize>().ok()
                                        } else {
                                            None
                                        }
                                    })
                                    .unwrap_or(0);
                                let body_start = hdr_end + 4;
                                if buf.len() >= body_start + content_len {
                                    break;
                                }
                            }
                            if buf.len() > 4 * 1024 * 1024 {
                                break;
                            }
                        }
                        let raw = String::from_utf8_lossy(&buf);
                        let body = raw.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
                        let ok = if let Ok(payload) = serde_json::from_str::<PayloadEnsinoAssistido>(body) {
                            if payload.nonce == expected_nonce {
                                if let Some(lib_mgr) = app_ref.try_state::<Arc<LibraryManager>>() {
                                    let html_obra = sessao_janela_assistida()
                                        .try_lock()
                                        .ok()
                                        .and_then(|s| s.html_obra.clone());
                                    if let Ok(cfg) = mam_source_integration::connectors::GerenciadorConectores::aprender_de_sessao(
                                        lib_mgr.raiz(),
                                        mam_source_integration::connectors::EntradaAprendizadoSessao {
                                            url_obra: &payload.url_obra,
                                            html_obra: html_obra.as_deref(),
                                            url_capitulo: &payload.url_capitulo,
                                            html_capitulo: payload.html_capitulo.as_deref(),
                                            passos_descoberta: payload.passos,
                                        },
                                    ) {
                                        let _ = app_ref.emit("assisted-window://learned", &cfg);
                                        true
                                    } else {
                                        false
                                    }
                                } else {
                                    false
                                }
                            } else {
                                false
                            }
                        } else {
                            false
                        };
                        let resp = if ok {
                            "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: application/json\r\nContent-Length: 11\r\n\r\n{\"ok\":true}"
                        } else {
                            "HTTP/1.1 400 Bad Request\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: application/json\r\nContent-Length: 12\r\n\r\n{\"ok\":false}"
                        };
                        let _ = stream.write_all(resp.as_bytes());
                    });
                }
            });
            (port, nonce)
        })
        .clone()
}

#[tauri::command]
async fn browser_abrir_janela_assistida(
    app: tauri::AppHandle,
    url: String,
) -> Result<(), String> {
    let parsed = tauri::Url::parse(url.trim()).map_err(|e| format!("URL inválida: {}", e))?;
    {
        let mut s = sessao_janela_assistida().lock().await;
        s.url_obra = Some(url.trim().to_string());
        s.html_obra = None;
    }

    if let Some(existing) = app.get_webview_window("mam-assistido") {
        let _ = existing.navigate(parsed);
        let _ = existing.set_focus();
        return Ok(());
    }

    let (teach_port, teach_nonce) = garantir_receptor_ensino_assistido(app.clone());
    let init_script = format!(
        r#"
        (() => {{
          if (window.__mamAssistidoInit) return;
          window.__mamAssistidoInit = true;
          const ORIGIN_KEY = 'mam_teach_origin_url';
          const STEPS_KEY = 'mam_teach_steps';
          if (!sessionStorage.getItem(ORIGIN_KEY)) {{
            sessionStorage.setItem(ORIGIN_KEY, location.href);
          }}
          const getSteps = () => {{
            try {{ return JSON.parse(sessionStorage.getItem(STEPS_KEY) || '[]'); }} catch {{ return []; }}
          }};
          const buildSelector = (el) => {{
            if (!el || !el.tagName) return '';
            if (el.id) return '#' + CSS.escape(el.id);
            const parts = [];
            let cur = el;
            for (let i = 0; i < 3 && cur && cur.tagName && cur.tagName !== 'BODY'; i++) {{
              let seg = cur.tagName.toLowerCase();
              const cls = typeof cur.className === 'string'
                ? cur.className.trim().split(/\s+/).filter(c => c && !/active|open|show|hover|focus/i.test(c)).slice(0, 2)
                : [];
              if (cls.length) seg += '.' + cls.map(c => CSS.escape(c)).join('.');
              parts.unshift(seg);
              cur = cur.parentElement;
            }}
            return parts.join(' > ');
          }};
          document.addEventListener('click', (ev) => {{
            const target = ev.target && ev.target.closest ? ev.target.closest('button, a, [role="button"], [role="menuitem"], [role="option"], li, div') : ev.target;
            if (!target || target.closest('#mam-teach-overlay')) return;
            const seletor = buildSelector(target);
            const texto = (target.textContent || '').replace(/\s+/g, ' ').trim().slice(0, 60);
            if (!seletor) return;
            const steps = getSteps();
            steps.push({{ seletor, texto_alvo: texto || null, tipo: 'click' }});
            sessionStorage.setItem(STEPS_KEY, JSON.stringify(steps.slice(-15)));
            const badge = document.getElementById('mam-teach-count');
            if (badge) badge.textContent = String(Math.min(steps.length, 15));
          }}, true);

          const mountOverlay = () => {{
            if (!document.body || document.getElementById('mam-teach-overlay')) return;
            const wrap = document.createElement('div');
            wrap.id = 'mam-teach-overlay';
            wrap.style.cssText = 'position:fixed;top:14px;right:14px;z-index:2147483647;font-family:Segoe UI,system-ui,sans-serif;';
            const btn = document.createElement('button');
            btn.type = 'button';
            btn.style.cssText = 'display:flex;align-items:center;gap:8px;padding:9px 14px;border-radius:10px;border:1px solid rgba(56,189,248,0.55);background:rgba(15,23,42,0.92);color:#f8fafc;font-size:13px;font-weight:600;cursor:pointer;box-shadow:0 8px 24px rgba(0,0,0,0.45);backdrop-filter:blur(8px);';
            btn.innerHTML = '<span>🎓 Ensinar caminho até o capítulo</span><span id="mam-teach-count" style="background:#0284c7;color:#fff;border-radius:999px;padding:1px 7px;font-size:11px;">' + getSteps().length + '</span>';
            btn.onclick = async () => {{
              btn.disabled = true;
              const orig = btn.innerHTML;
              btn.textContent = '⏳ Salvando caminho...';
              try {{
                const resp = await fetch('http://127.0.0.1:{teach_port}/teach', {{
                  method: 'POST',
                  headers: {{ 'Content-Type': 'application/json' }},
                  body: JSON.stringify({{
                    nonce: '{teach_nonce}',
                    url_obra: sessionStorage.getItem(ORIGIN_KEY) || location.href,
                    url_capitulo: location.href,
                    passos: getSteps(),
                    html_capitulo: document.documentElement ? document.documentElement.outerHTML : ''
                  }})
                }});
                if (resp.ok) {{
                  btn.textContent = '✅ Caminho aprendido!';
                  sessionStorage.setItem(STEPS_KEY, '[]');
                  setTimeout(() => {{ btn.innerHTML = orig; btn.disabled = false; }}, 2200);
                }} else {{
                  btn.textContent = '❌ Erro ao ensinar';
                  setTimeout(() => {{ btn.innerHTML = orig; btn.disabled = false; }}, 2000);
                }}
              }} catch {{
                btn.textContent = '❌ Falha local';
                setTimeout(() => {{ btn.innerHTML = orig; btn.disabled = false; }}, 2000);
              }}
            }};
            wrap.appendChild(btn);
            document.body.appendChild(wrap);
          }};
          if (document.readyState === 'loading') {{
            document.addEventListener('DOMContentLoaded', mountOverlay);
          }} else {{
            mountOverlay();
          }}
        }})();
        "#
    );

    let app_handle = app.clone();
    let app_evt = app.clone();
    tauri::WebviewWindowBuilder::new(&app, "mam-assistido", tauri::WebviewUrl::External(parsed))
        .title("MAM — Navegador Assistido (Auto-captura ativa)")
        .inner_size(1120.0, 820.0)
        .initialization_script(&init_script)
        .on_page_load(move |win, payload| {
            if payload.event() != tauri::webview::PageLoadEvent::Finished {
                return;
            }
            let app_inner = app_handle.clone();
            let win_clone = win.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(900)).await;
                let Ok(cap) = capturar_janela_assistida_do_webview(&win_clone).await else {
                    return;
                };
                if eh_pagina_desafio_humano(&cap.html) {
                    return;
                }

                // Atualiza estado da sessão e executa aprendizado passivo se houve transição obra -> capítulo
                let mut aprendizado_emit: Option<mam_source_integration::connectors::ConectorSiteConfig> = None;
                {
                    let mut s = sessao_janela_assistida().lock().await;
                    let cap_norm = cap.url.trim_end_matches('/').to_string();
                    match s.url_obra.clone() {
                        Some(ref u_obra) if u_obra.trim_end_matches('/') == cap_norm => {
                            s.html_obra = Some(cap.html.clone());
                        }
                        Some(ref u_obra)
                            if mesmo_host(u_obra, &cap.url) && cap.urls_imagens.len() >= 3 =>
                        {
                            if let Some(lib_mgr) = app_inner.try_state::<Arc<LibraryManager>>() {
                                if let Ok(cfg) = mam_source_integration::connectors::GerenciadorConectores::aprender_de_sessao(
                                    lib_mgr.raiz(),
                                    mam_source_integration::connectors::EntradaAprendizadoSessao {
                                        url_obra: u_obra,
                                        html_obra: s.html_obra.as_deref(),
                                        url_capitulo: &cap.url,
                                        html_capitulo: Some(&cap.html),
                                        passos_descoberta: Vec::new(),
                                    },
                                ) {
                                    aprendizado_emit = Some(cfg);
                                }
                            }
                        }
                        None => {
                            s.url_obra = Some(cap.url.clone());
                            s.html_obra = Some(cap.html.clone());
                        }
                        _ => {}
                    }
                }

                let _ = app_inner.emit("assisted-window://captured", &cap);
                if let Some(cfg) = aprendizado_emit {
                    let _ = app_inner.emit("assisted-window://learned", &cfg);
                }
            });
        })
        .build()
        .map_err(|e| format!("Falha ao abrir janela assistida: {}", e))?;
    if let Some(win) = app.get_webview_window("mam-assistido") {
        win.on_window_event(move |event| {
            if matches!(
                event,
                tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed
            ) {
                let _ = app_evt.emit("assisted-window://closed", ());
            }
        });
    }
    Ok(())
}

#[tauri::command]
async fn browser_fechar_janela_assistida(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("mam-assistido") {
        let _ = existing.close();
    }
    let _ = app.emit("assisted-window://closed", ());
    Ok(())
}

async fn capturar_janela_assistida_do_webview(
    win: &tauri::WebviewWindow,
) -> Result<CapturaJanelaAssistida, String> {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Falha ao iniciar receptor local de captura: {}", e))?;
    let port = listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .port();
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(1)
        .to_string();

    let script = format!(
        r#"(function(){{
            try {{
                var imgs = Array.from(document.querySelectorAll('img')).map(function(i){{
                    return i.getAttribute('data-url') || i.getAttribute('data-original') || i.getAttribute('data-lazy-src') || i.getAttribute('data-src') || i.currentSrc || i.src || '';
                }}).filter(function(u){{ return u && u.indexOf('http') === 0; }});
                var xhrs = [];
                try {{
                    xhrs = performance.getEntriesByType('resource')
                        .filter(function(r){{ return r.initiatorType === 'fetch' || r.initiatorType === 'xmlhttprequest'; }})
                        .map(function(r){{ return r.name; }})
                        .filter(function(u){{ return u && u.indexOf('http') === 0; }})
                        .slice(-20);
                }} catch(e) {{}}
                var extraLinks = [];
                try {{
                    var coletarDe = function(root) {{
                        if (!root || !root.querySelectorAll) return;
                        root.querySelectorAll('a[href],[data-href],[data-url],[data-link]').forEach(function(el){{
                            var h = el.getAttribute('href') || el.getAttribute('data-href') || el.getAttribute('data-url') || el.getAttribute('data-link') || '';
                            if (h && h.indexOf('#') !== 0 && h.indexOf('javascript:') !== 0) {{
                                try {{ extraLinks.push(new URL(h, location.href).href); }} catch(e) {{}}
                            }}
                        }});
                        root.querySelectorAll('*').forEach(function(el){{
                            if (el.shadowRoot) coletarDe(el.shadowRoot);
                        }});
                    }};
                    coletarDe(document);
                }} catch(e) {{}}
                var htmlBase = document.documentElement ? document.documentElement.outerHTML : '';
                if (extraLinks.length > 0) {{
                    var uniq = Array.from(new Set(extraLinks)).slice(0, 800);
                    htmlBase += '\n<!-- MAM_EXTRACTED_LINKS -->\n<div data-mam-links="1">' +
                        uniq.map(function(u){{ return '<a href="' + u.replace(/"/g, '&quot;') + '">Cap</a>'; }}).join('') +
                        '</div>';
                }}
                var payload = JSON.stringify({{
                    url: location.href,
                    html: htmlBase,
                    urls_imagens: imgs,
                    xhr_endpoints: xhrs
                }});
                fetch('http://127.0.0.1:{}/capture?nonce={}', {{
                    method: 'POST',
                    mode: 'no-cors',
                    body: payload
                }});
            }} catch(e) {{}}
        }})();"#,
        port, nonce
    );

    win.eval(&script)
        .map_err(|e| format!("Falha ao consultar janela assistida: {}", e))?;

    let nonce_esperado = format!("nonce={}", nonce);
    let captura = tokio::task::spawn_blocking(move || -> Result<CapturaJanelaAssistida, String> {
        listener
            .set_nonblocking(false)
            .map_err(|e| e.to_string())?;
        let (mut stream, _) = listener
            .accept()
            .map_err(|e| format!("Nenhuma resposta recebida da janela: {}", e))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(6)));

        const MAX_CAPTURA_BYTES: usize = 32 * 1024 * 1024;
        let mut buf = Vec::new();
        let mut tmp = [0u8; 8192];
        let mut header_end: Option<usize> = None;
        let mut content_length: usize = 0;

        loop {
            let n = stream.read(&mut tmp).unwrap_or(0);
            if n == 0 {
                break;
            }
            if buf.len() + n > MAX_CAPTURA_BYTES {
                return Err("Captura excedeu o limite de segurança (32 MB)".to_string());
            }
            buf.extend_from_slice(&tmp[..n]);
            if header_end.is_none() {
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    header_end = Some(pos + 4);
                    let hdr = String::from_utf8_lossy(&buf[..pos]);
                    if !hdr.contains(&nonce_esperado) {
                        return Err("Token de captura inválido".to_string());
                    }
                    for line in hdr.lines() {
                        if let Some((k, v)) = line.split_once(':') {
                            if k.trim().eq_ignore_ascii_case("content-length") {
                                content_length = v.trim().parse::<usize>().unwrap_or(0);
                            }
                        }
                    }
                }
            }
            if let Some(he) = header_end {
                if buf.len() >= he + content_length {
                    break;
                }
            }
        }

        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
        let he = header_end.ok_or_else(|| "Resposta HTTP inválida da captura".to_string())?;
        let body_slice = &buf[he..(he + content_length).min(buf.len())];
        serde_json::from_slice::<CapturaJanelaAssistida>(body_slice)
            .map_err(|e| format!("Falha ao decodificar captura: {}", e))
    });

    match tokio::time::timeout(std::time::Duration::from_secs(8), captura).await {
        Ok(Ok(res)) => res,
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("Tempo esgotado na captura automática (site pode bloquear localhost por CSP). Use Ctrl+U / Ctrl+A / Ctrl+C no navegador e cole no campo HTML.".to_string()),
    }
}

#[tauri::command]
async fn browser_capturar_janela_assistida(
    app: tauri::AppHandle,
) -> Result<CapturaJanelaAssistida, String> {
    let win = app
        .get_webview_window("mam-assistido")
        .ok_or_else(|| "Abra primeiro a Janela Assistida antes de capturar.".to_string())?;
    capturar_janela_assistida_do_webview(&win).await
}

#[tauri::command]
async fn browser_ensinar_padrao_capitulo(
    app: tauri::AppHandle,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    url_obra: String,
) -> Result<mam_source_integration::connectors::ConectorSiteConfig, String> {
    let win = app
        .get_webview_window("mam-assistido")
        .ok_or_else(|| "Abra a Janela Assistida e entre em um capítulo antes de ensinar.".to_string())?;
    let url_atual = win.url().map_err(|e| e.to_string())?;
    let html_cap = capturar_janela_assistida_do_webview(&win)
        .await
        .ok()
        .map(|c| c.html);
    let html_obra = {
        let s = sessao_janela_assistida().lock().await;
        s.html_obra.clone()
    };
    mam_source_integration::connectors::GerenciadorConectores::aprender_de_sessao(
        library_manager.raiz(),
        mam_source_integration::connectors::EntradaAprendizadoSessao {
            url_obra: &url_obra,
            html_obra: html_obra.as_deref(),
            url_capitulo: url_atual.as_str(),
            html_capitulo: html_cap.as_deref(),
            passos_descoberta: Vec::new(),
        },
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn source_descobrir_por_link(
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    url_obra: String,
    html: Option<String>,
    idioma_preferido: Option<String>,
) -> Result<mam_source_integration::extractors::ObraExtraidaPorLink, String> {
    mam_interface::source_descobrir_por_link(
        library_manager.inner().clone(),
        url_obra,
        html,
        idioma_preferido,
    )
    .await
}

#[tauri::command]
async fn library_listar_obras_resumo(
    db: tauri::State<'_, Arc<Database>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
) -> Result<Vec<ObraResumo>, String> {
    if_library_listar_obras_resumo(db.inner().clone(), library_manager.inner().clone()).await
}

#[tauri::command]
async fn source_listar_historico_downloads(
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Vec<DownloadLogItem>, String> {
    if_source_listar_historico_downloads(db.inner().clone()).await
}

#[tauri::command]
async fn source_status_operacao(
    source_manager: tauri::State<'_, Arc<SourceIntegrationManager>>,
    id_operacao: String,
) -> Result<Option<StatusOperacao>, String> {
    if_source_status_operacao(source_manager.inner().clone(), id_operacao).await
}

#[tauri::command]
async fn reader_obter_pagina(
    archive_manager: tauri::State<'_, Arc<ArchiveManager>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    cache: tauri::State<'_, Arc<CachePaginas>>,
    caminho_cbz: String,
    indice: usize,
) -> Result<PaginaExtraida, String> {
    if_reader_obter_pagina(
        archive_manager.inner().clone(),
        library_manager.inner().clone(),
        cache.inner().clone(),
        caminho_cbz,
        indice,
    )
    .await
}

#[tauri::command]
async fn reader_salvar_progresso(
    db: tauri::State<'_, Arc<Database>>,
    capitulo_id: String,
    pagina: usize,
) -> Result<(), String> {
    if_reader_salvar_progresso(db.inner().clone(), capitulo_id, pagina).await
}

#[tauri::command]
async fn reader_obter_progresso(
    db: tauri::State<'_, Arc<Database>>,
    capitulo_id: String,
) -> Result<usize, String> {
    if_reader_obter_progresso(db.inner().clone(), capitulo_id).await
}

#[tauri::command]
async fn reader_alternar_favorito(
    db: tauri::State<'_, Arc<Database>>,
    alvo_id: String,
) -> Result<bool, String> {
    if_reader_alternar_favorito(db.inner().clone(), alvo_id).await
}

#[tauri::command]
async fn reader_adicionar_marcador(
    db: tauri::State<'_, Arc<Database>>,
    capitulo_id: String,
    pagina: usize,
    nota: String,
) -> Result<(), String> {
    if_reader_adicionar_marcador(db.inner().clone(), capitulo_id, pagina, nota).await
}

#[tauri::command]
async fn reader_listar_marcadores(
    db: tauri::State<'_, Arc<Database>>,
    capitulo_id: String,
) -> Result<Vec<MarcadorPagina>, String> {
    if_reader_listar_marcadores(db.inner().clone(), capitulo_id).await
}

#[tauri::command]
async fn reader_listar_marcadores_obra(
    db: tauri::State<'_, Arc<Database>>,
    obra_id: String,
) -> Result<Vec<MarcadorObra>, String> {
    if_reader_listar_marcadores_obra(db.inner().clone(), obra_id).await
}

#[tauri::command]
async fn transfer_copia_integral(
    transfer_manager: tauri::State<'_, Arc<TransferManager>>,
    origem: String,
    destino: String,
) -> Result<RelatorioTransferencia, String> {
    if_transfer_copia_integral(transfer_manager.inner().clone(), origem, destino).await
}

#[tauri::command]
async fn transfer_seletiva(
    transfer_manager: tauri::State<'_, Arc<TransferManager>>,
    origem: String,
    destino: String,
    caminhos_relativos: Vec<String>,
) -> Result<RelatorioTransferencia, String> {
    if_transfer_seletiva(transfer_manager.inner().clone(), origem, destino, caminhos_relativos).await
}

#[tauri::command]
async fn transfer_empacotar_container(
    db: tauri::State<'_, Arc<Database>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    transfer_manager: tauri::State<'_, Arc<TransferManager>>,
    pasta_destino: Option<String>,
    nome_container: String,
) -> Result<RelatorioContainer, String> {
    if_transfer_empacotar_container(
        db.inner().clone(),
        library_manager.inner().clone(),
        transfer_manager.inner().clone(),
        pasta_destino,
        nome_container,
    )
    .await
}

#[tauri::command]
async fn sync_comparar_bibliotecas(
    transfer_manager: tauri::State<'_, Arc<TransferManager>>,
    origem: String,
    destino: String,
) -> Result<DiferencaBibliotecas, String> {
    if_sync_comparar_bibliotecas(transfer_manager.inner().clone(), origem, destino).await
}

#[tauri::command]
async fn sync_sincronizar_bibliotecas(
    transfer_manager: tauri::State<'_, Arc<TransferManager>>,
    origem: String,
    destino: String,
    permitir_sobrescrita: bool,
) -> Result<RelatorioTransferencia, String> {
    if_sync_sincronizar_bibliotecas(transfer_manager.inner().clone(), origem, destino, permitir_sobrescrita).await
}

#[tauri::command]
async fn ai_health(
    ai_manager: tauri::State<'_, Arc<AiEngineManager>>,
) -> Result<serde_json::Value, String> {
    if_ai_health(ai_manager.inner().clone()).await
}

#[tauri::command]
async fn ai_processar_pagina(
    ai_manager: tauri::State<'_, Arc<AiEngineManager>>,
    caminho_imagem: String,
    idioma_origem: String,
) -> Result<serde_json::Value, String> {
    if_ai_processar_pagina(ai_manager.inner().clone(), caminho_imagem, idioma_origem).await
}

#[tauri::command]
async fn ai_listar_modelos(
    ai_manager: tauri::State<'_, Arc<AiEngineManager>>,
    diretorios: Vec<String>,
) -> Result<Vec<ModeloInfo>, String> {
    if_ai_listar_modelos(ai_manager.inner().clone(), diretorios).await
}

#[tauri::command]
async fn ai_listar_resultados_capitulo(
    db: tauri::State<'_, Arc<Database>>,
    capitulo_id: String,
) -> Result<Vec<ResultadoIA>, String> {
    if_ai_listar_resultados_capitulo(db.inner().clone(), capitulo_id).await
}

#[tauri::command]
async fn ai_revisar_resultado(
    db: tauri::State<'_, Arc<Database>>,
    resultado_id: String,
    resultado_json_revisado: String,
) -> Result<(), String> {
    if_ai_revisar_resultado(db.inner().clone(), resultado_id, resultado_json_revisado).await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn ai_processar_e_salvar_pagina(
    ai_manager: tauri::State<'_, Arc<AiEngineManager>>,
    archive_manager: tauri::State<'_, Arc<ArchiveManager>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    cache: tauri::State<'_, Arc<CachePaginas>>,
    db: tauri::State<'_, Arc<Database>>,
    capitulo_id: String,
    caminho_cbz: String,
    indice: usize,
    idioma_origem: String,
    idioma_destino: String,
    caminho_modelo: Option<String>,
) -> Result<ResultadoIA, String> {
    if_ai_processar_e_salvar_pagina(
        ai_manager.inner().clone(),
        archive_manager.inner().clone(),
        library_manager.inner().clone(),
        cache.inner().clone(),
        db.inner().clone(),
        capitulo_id,
        caminho_cbz,
        indice,
        idioma_origem,
        idioma_destino,
        caminho_modelo,
    )
    .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn ai_processar_capitulo(
    ai_manager: tauri::State<'_, Arc<AiEngineManager>>,
    archive_manager: tauri::State<'_, Arc<ArchiveManager>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    cache: tauri::State<'_, Arc<CachePaginas>>,
    db: tauri::State<'_, Arc<Database>>,
    capitulo_id: String,
    caminho_cbz: String,
    total_paginas: usize,
    idioma_origem: String,
    idioma_destino: String,
    caminho_modelo: Option<String>,
) -> Result<Vec<ResultadoIA>, String> {
    if_ai_processar_capitulo(
        ai_manager.inner().clone(),
        archive_manager.inner().clone(),
        library_manager.inner().clone(),
        cache.inner().clone(),
        db.inner().clone(),
        capitulo_id,
        caminho_cbz,
        total_paginas,
        idioma_origem,
        idioma_destino,
        caminho_modelo,
    )
    .await
}

#[tauri::command]
async fn source_listar_extratores() -> Result<Vec<ExtratorInfo>, String> {
    if_source_listar_extratores().await
}

#[tauri::command]
async fn source_importar_extrator(
    db: tauri::State<'_, Arc<Database>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    entrada: EntradaImportacao,
) -> Result<ResultadoImportacao, String> {
    if_source_importar_extrator(db.inner().clone(), library_manager.inner().clone(), entrada).await
}

#[tauri::command]
async fn library_excluir_obra(
    db: tauri::State<'_, Arc<Database>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    obra_id: String,
    remover_arquivos: bool,
) -> Result<(), String> {
    mam_interface::library_excluir_obra(
        db.inner().clone(),
        library_manager.inner().clone(),
        obra_id,
        remover_arquivos,
    )
    .await
}

#[tauri::command]
async fn library_agrupar_obras(
    db: tauri::State<'_, Arc<Database>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    obras_ids: Vec<String>,
    titulo_destino: String,
    obra_destino_id: Option<String>,
) -> Result<Obra, String> {
    mam_interface::library_agrupar_obras(
        db.inner().clone(),
        library_manager.inner().clone(),
        obras_ids,
        titulo_destino,
        obra_destino_id,
    )
    .await
}

#[tauri::command]
async fn library_criar_volume_com_capitulos(
    db: tauri::State<'_, Arc<Database>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    obra_id: String,
    numero: i32,
    titulo: Option<String>,
    capitulo_ids: Vec<String>,
) -> Result<Volume, String> {
    mam_interface::library_criar_volume_com_capitulos(
        db.inner().clone(),
        library_manager.inner().clone(),
        obra_id,
        numero,
        titulo,
        capitulo_ids,
    )
    .await
}

#[tauri::command]
async fn library_renomear_volume(
    db: tauri::State<'_, Arc<Database>>,
    volume_id: String,
    numero: i32,
    titulo: Option<String>,
) -> Result<(), String> {
    mam_interface::library_renomear_volume(db.inner().clone(), volume_id, numero, titulo).await
}

#[tauri::command]
async fn library_renomear_capitulo(
    db: tauri::State<'_, Arc<Database>>,
    capitulo_id: String,
    novo_titulo: Option<String>,
) -> Result<(), String> {
    mam_interface::library_renomear_capitulo(db.inner().clone(), capitulo_id, novo_titulo).await
}

#[tauri::command]
async fn library_listar_historico_exclusoes(
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Vec<DownloadLogItem>, String> {
    mam_interface::library_listar_historico_exclusoes(db.inner().clone()).await
}

#[tauri::command]
async fn library_excluir_volume(
    db: tauri::State<'_, Arc<Database>>,
    volume_id: String,
) -> Result<(), String> {
    mam_interface::library_excluir_volume(db.inner().clone(), volume_id).await
}

#[tauri::command]
async fn library_listar_historico_renomeacoes(
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Vec<DownloadLogItem>, String> {
    mam_interface::library_listar_historico_renomeacoes(db.inner().clone()).await
}

#[tauri::command]
async fn library_limpar_historico_logs(
    db: tauri::State<'_, Arc<Database>>,
    tipo: Option<String>,
) -> Result<(), String> {
    mam_interface::library_limpar_historico_logs(db.inner().clone(), tipo).await
}

#[tauri::command]
async fn reader_remover_marcador(
    db: tauri::State<'_, Arc<Database>>,
    capitulo_id: String,
    pagina: usize,
) -> Result<(), String> {
    mam_interface::reader_remover_marcador(db.inner().clone(), capitulo_id, pagina).await
}

#[tauri::command]
async fn library_excluir_capitulo(
    db: tauri::State<'_, Arc<Database>>,
    library_manager: tauri::State<'_, Arc<LibraryManager>>,
    capitulo_id: String,
    remover_arquivo: bool,
) -> Result<(), String> {
    if_library_excluir_capitulo(
        db.inner().clone(),
        library_manager.inner().clone(),
        capitulo_id,
        remover_arquivo,
    )
    .await
}

#[tauri::command]
async fn reader_marcar_lido(
    db: tauri::State<'_, Arc<Database>>,
    capitulo_id: String,
    lido: bool,
) -> Result<(), String> {
    if_reader_marcar_lido(db.inner().clone(), capitulo_id, lido).await
}

#[tauri::command]
async fn reader_listar_lidos(
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Vec<String>, String> {
    if_reader_listar_lidos(db.inner().clone()).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .invoke_handler(tauri::generate_handler![
      health_check,
      db_health,
      db_list_obras,
      chapter_detectar,
      chapter_listar_por_obra,
      library_raiz,
      library_criar_obra,
      library_listar_obras,
      library_obter_detalhes_obra,
      library_criar_volume,
      library_atualizar_metadados,
      archive_criar_cbz,
      archive_ler_cbz,
      archive_validar_cbz,
      library_importar_arquivo_local,
      system_listar_diretorio,
      system_selecionar_arquivo_local,
      source_listar_fontes,
      source_buscar_obras,
      source_listar_capitulos,
      source_verificar_duplicatas,
      source_arquivar_capitulos,
      source_iniciar_arquivamento,
      source_listar_operacoes,
      source_status_operacao,
      reader_obter_pagina,
      reader_salvar_progresso,
      reader_obter_progresso,
      reader_alternar_favorito,
      reader_adicionar_marcador,
      reader_remover_marcador,
      reader_listar_marcadores,
      reader_listar_marcadores_obra,
      transfer_copia_integral,
      transfer_seletiva,
      transfer_empacotar_container,
      sync_comparar_bibliotecas,
      sync_sincronizar_bibliotecas,
      ai_health,
      ai_processar_pagina,
      ai_listar_modelos,
      ai_listar_resultados_capitulo,
      ai_revisar_resultado,
      ai_processar_e_salvar_pagina,
      ai_processar_capitulo,
      source_listar_extratores,
      source_importar_extrator,
      library_excluir_capitulo,
      library_excluir_obra,
      library_agrupar_obras,
      library_criar_volume_com_capitulos,
      library_renomear_volume,
      library_renomear_capitulo,
      library_listar_historico_exclusoes,
      library_excluir_volume,
      library_listar_historico_renomeacoes,
      library_limpar_historico_logs,
      reader_marcar_lido,
      reader_listar_lidos,
      source_obter_capa,
      source_descobrir_por_link,
      browser_abrir_janela_assistida,
      browser_fechar_janela_assistida,
      browser_capturar_janela_assistida,
      browser_ensinar_padrao_capitulo,
      source_pausar_operacao,
      source_retomar_operacao,
      source_cancelar_operacao,
      source_limpar_operacoes_finalizadas,
      bridge_obter_info,
      bridge_rotacionar_token,
      source_buscar_obras_por_conector,
      source_listar_conectores,
      source_definir_conector_habilitado,
      source_saude_fontes,
      source_pesquisa_federada,
      system_otimizar_espaco,
      source_verificar_atualizacao_conectores,
      source_atualizar_conectores_remoto,
      source_importar_conector_json,
      library_listar_obras_resumo,
      source_listar_historico_downloads,
    ])
    .setup(|app| {
      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }

      // Resolve a raiz portátil da biblioteca:
      // 1. MAM_LIBRARY_DIR (variável de ambiente explícita)
      // 2. Pasta portátil ao lado do executável (se existir System/database.db ou MAM_LIBRARY)
      // 3. Fallback para app_data_dir() do sistema
      let app_handle = app.handle();
      let raiz_biblioteca = resolver_raiz_biblioteca(app_handle);
      let sistema_dir = raiz_biblioteca.join("System");
      let _ = std::fs::create_dir_all(&sistema_dir);
      let caminho_db = sistema_dir.join("database.db");

      // Abre o banco de dados SQLite (runtime do Tauri executa setup de forma síncrona)
      let db = tokio::runtime::Runtime::new().unwrap().block_on(async {
        Database::abrir(caminho_db, raiz_biblioteca.clone()).await
          .expect("Falha ao inicializar banco de dados SQLite")
      });

      let db_arc = Arc::new(db);
      app.manage(db_arc.clone());

      // Inicializa o Cache L1 LRU de páginas em memória (máximo 64 páginas ou 64 MiB)
      let cache_paginas: Arc<CachePaginas> = Arc::new(tokio::sync::Mutex::new(
        CacheL1Lru::nova_com_limite_bytes(64, 64 * 1024 * 1024),
      ));
      app.manage(cache_paginas);

      // Inicializa o ChapterManager como estado
      let chapter_manager = ChapterManager::nova(db_arc.clone(), raiz_biblioteca.clone());
      app.manage(Arc::new(chapter_manager));

      // Inicializa o LibraryManager como estado
      let library_manager = Arc::new(LibraryManager::nova(db_arc.clone(), raiz_biblioteca));
      app.manage(library_manager.clone());

      // Inicia a ponte HTTP loopback (127.0.0.1) para a Extensão Web
      let bridge_rt_db = db_arc.clone();
      let bridge_rt_lm = library_manager.clone();
      if let Ok(bridge_state) = tauri::async_runtime::block_on(async {
        mam_interface::bridge::iniciar_ponte_local(bridge_rt_db, bridge_rt_lm)
      }) {
        app.manage(bridge_state);
      }

      // Inicializa o ArchiveManager como estado
      let archive_manager = ArchiveManager::nova(db_arc.clone());
      app.manage(Arc::new(archive_manager));

      // Inicializa o SourceIntegrationManager com fonte pública autorizada
      let source_manager = SourceIntegrationManager::nova(db_arc);
      let _ = tokio::runtime::Runtime::new().unwrap().block_on(async {
        source_manager
          .registrar_fonte(Arc::new(MangaDexFonte::nova()))
          .await
      });
      app.manage(Arc::new(source_manager));

      // Registra fallback automático via Janela Assistida (`mam-assistido`) para capítulos protegidos por Cloudflare
      let app_assistido = app.handle().clone();
      let trava_assistido = Arc::new(tokio::sync::Mutex::new(()));
      mam_source_integration::extractors::registrar_fallback_janela_assistida(Arc::new(move |url_cap| {
        let app_ref = app_assistido.clone();
        let trava = trava_assistido.clone();
        Box::pin(async move {
          let _guard = trava.lock().await;
          let win = app_ref
            .get_webview_window("mam-assistido")
            .ok_or_else(|| mam_source_integration::SourceError::Operacao("Janela Assistida fechada".to_string()))?;
          let parsed = tauri::Url::parse(url_cap.trim())
            .map_err(|e| mam_source_integration::SourceError::Operacao(e.to_string()))?;
          win.navigate(parsed)
            .map_err(|e| mam_source_integration::SourceError::Operacao(e.to_string()))?;
          tokio::time::sleep(std::time::Duration::from_millis(1800)).await;

          for _ in 0..10 {
            if let Ok(cap) = capturar_janela_assistida_do_webview(&win).await {
              let via_html = mam_source_integration::extractors::extrair_urls_imagens_html(&cap.html);
              if via_html.len() >= 2 {
                return Ok(via_html);
              }
              if cap.urls_imagens.len() >= 2 {
                return Ok(cap.urls_imagens);
              }
            }
            tokio::time::sleep(std::time::Duration::from_millis(900)).await;
          }
          Err(mam_source_integration::SourceError::Operacao(
            "Janela Assistida não encontrou páginas carregadas para este capítulo".to_string(),
          ))
        })
      }));

      // Inicializa o TransferManager como estado
      let transfer_manager = TransferManager::nova();
      app.manage(Arc::new(transfer_manager));

      // Inicializa o AiEngineManager como estado (prioriza runtime Python embutido)
      let ai_manager = AiEngineManager::nova(
        AiEngineManager::detectar_executavel_python(),
        AiEngineManager::detectar_diretorio_padrao(),
      );
      app.manage(Arc::new(ai_manager));

      Ok(())
    })
    .on_window_event(|window, event| {
      if let tauri::WindowEvent::CloseRequested { .. } = event {
        if window.label() != "main" {
          return;
        }
        if let Some(assistida) = window.app_handle().get_webview_window("mam-assistido") {
          let _ = assistida.close();
        }
        let sm_opt = window.try_state::<Arc<SourceIntegrationManager>>().map(|s| s.inner().clone());
        let ai_opt = window.try_state::<Arc<AiEngineManager>>().map(|a| a.inner().clone());
        let db_opt = window.try_state::<Arc<Database>>().map(|d| d.inner().clone());
        let _ = tauri::async_runtime::block_on(async move {
          let _ = tokio::time::timeout(std::time::Duration::from_millis(1500), async {
            if let Some(sm) = sm_opt {
              sm.pausar_todas_operacoes_ativas().await;
            }
            if let Some(ai) = ai_opt {
              ai.encerrar_se_ativo().await;
            }
            if let Some(db_ref) = db_opt {
              let _ = db_ref.checkpoint_truncar().await;
            }
          })
          .await;
        });
        #[cfg(windows)]
        {
          use std::os::windows::process::CommandExt;
          let _ = std::process::Command::new("powershell")
            .args([
              "-NoProfile",
              "-WindowStyle",
              "Hidden",
              "-Command",
              "Get-CimInstance Win32_Process -Filter \"Name='msedge.exe' OR Name='chrome.exe'\" | Where-Object { $_.CommandLine -like '*mam_cdp_*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }",
            ])
            .creation_flags(0x08000000)
            .spawn();
        }
        window.app_handle().exit(0);
      }
    })
    .run(tauri::generate_context!())
    .expect("error while building tauri application");
}

/// Resolve a raiz da biblioteca priorizando portabilidade em SSD/mídia externa.
fn resolver_raiz_biblioteca(app_handle: &tauri::AppHandle) -> PathBuf {
    if let Ok(env_dir) = std::env::var("MAM_LIBRARY_DIR") {
        let trimmed = env_dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            if exe_dir.join("System/database.db").exists() {
                return exe_dir.to_path_buf();
            }
            let pasta_portatil = exe_dir.join("MAM_LIBRARY");
            if pasta_portatil.exists() {
                return pasta_portatil;
            }
        }
    }

    app_handle
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
}
