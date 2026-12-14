use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use mam_database::Database;
use mam_library::LibraryManager;
use mam_source_integration::connectors::{EntradaAprendizadoSessao, GerenciadorConectores};
use mam_source_integration::extractors::EntradaImportacao;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::RwLock;

const MAX_BODY_BYTES: usize = 32 * 1024 * 1024;
const DEFAULT_BRIDGE_PORT: u16 = 47821;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeInfo {
    pub porta: u16,
    pub token: String,
    pub url_base: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BridgePersisted {
    token: String,
    porta: u16,
}

pub struct BridgeState {
    pub porta: u16,
    pub token: RwLock<String>,
    pub raiz_biblioteca: PathBuf,
}

impl BridgeState {
    pub async fn info(&self) -> BridgeInfo {
        let token = self.token.read().await.clone();
        BridgeInfo {
            porta: self.porta,
            token,
            url_base: format!("http://127.0.0.1:{}", self.porta),
        }
    }

    pub async fn rotacionar_token(&self) -> Result<BridgeInfo, String> {
        let novo = gerar_token();
        {
            let mut guard = self.token.write().await;
            *guard = novo.clone();
        }
        salvar_bridge_json(&self.raiz_biblioteca, self.porta, &novo)?;
        Ok(BridgeInfo {
            porta: self.porta,
            token: novo,
            url_base: format!("http://127.0.0.1:{}", self.porta),
        })
    }
}

fn gerar_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(1);
    let pid = std::process::id() as u128;
    let stack_addr = (&nanos as *const u128) as u128;
    let a = nanos ^ (pid.wrapping_shl(32)) ^ stack_addr;
    let b = nanos.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    format!("{:016x}{:016x}", a as u64, b as u64)
}

fn caminho_bridge_json(raiz: &Path) -> PathBuf {
    raiz.join("System").join("bridge.json")
}

fn carregar_ou_gerar_token(raiz: &Path) -> String {
    let path = caminho_bridge_json(raiz);
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(cfg) = serde_json::from_str::<BridgePersisted>(&raw) {
            if cfg.token.trim().len() >= 16 {
                return cfg.token.trim().to_string();
            }
        }
    }
    gerar_token()
}

fn salvar_bridge_json(raiz: &Path, porta: u16, token: &str) -> Result<(), String> {
    let path = caminho_bridge_json(raiz);
    if let Some(pai) = path.parent() {
        std::fs::create_dir_all(pai).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(&BridgePersisted {
        token: token.to_string(),
        porta,
    })
    .map_err(|e| e.to_string())?;
    std::fs::write(&path, json.as_bytes()).map_err(|e| e.to_string())
}

pub fn iniciar_ponte_local(
    db: Arc<Database>,
    library_manager: Arc<LibraryManager>,
) -> Result<Arc<BridgeState>, String> {
    let std_listener = std::net::TcpListener::bind(("127.0.0.1", DEFAULT_BRIDGE_PORT))
        .or_else(|_| std::net::TcpListener::bind(("127.0.0.1", 0)))
        .map_err(|e| format!("Falha ao abrir ponte local: {}", e))?;
    std_listener
        .set_nonblocking(true)
        .map_err(|e| format!("Falha ao configurar listener nonblocking: {}", e))?;
    let porta = std_listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .port();

    let raiz = library_manager.raiz().to_path_buf();
    let token = carregar_ou_gerar_token(&raiz);
    let _ = salvar_bridge_json(&raiz, porta, &token);

    let state = Arc::new(BridgeState {
        porta,
        token: RwLock::new(token),
        raiz_biblioteca: raiz,
    });

    let state_clone = state.clone();
    tokio::spawn(async move {
        let Ok(listener) = TcpListener::from_std(std_listener) else {
            return;
        };
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let st = state_clone.clone();
            let db_c = db.clone();
            let lm_c = library_manager.clone();
            tokio::spawn(async move {
                let _ = processar_conexao(stream, st, db_c, lm_c).await;
            });
        }
    });

    Ok(state)
}

fn origem_permitida(origin: Option<&str>) -> bool {
    match origin.map(str::trim).filter(|s| !s.is_empty()) {
        None => true,
        Some(o) => {
            o.starts_with("chrome-extension://")
                || o.starts_with("moz-extension://")
                || o.starts_with("edge-extension://")
        }
    }
}

async fn processar_conexao(
    mut stream: TcpStream,
    state: Arc<BridgeState>,
    db: Arc<Database>,
    library_manager: Arc<LibraryManager>,
) -> Result<(), String> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 8192];
    let mut header_end: Option<usize> = None;
    let mut content_length: usize = 0;

    loop {
        let n = stream.read(&mut tmp).await.map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        if buf.len() + n > MAX_BODY_BYTES {
            responder_json(&mut stream, 413, "*", r#"{"erro":"Payload muito grande"}"#).await?;
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if header_end.is_none() {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = Some(pos + 4);
                let head_str = String::from_utf8_lossy(&buf[..pos + 4]);
                for line in head_str.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("content-length") {
                            content_length = v.trim().parse::<usize>().unwrap_or(0);
                        }
                    }
                }
            }
        }
        if let Some(hend) = header_end {
            if buf.len() >= hend + content_length {
                break;
            }
        }
    }

    let Some(hend) = header_end else {
        return Ok(());
    };
    let head_str = String::from_utf8_lossy(&buf[..hend]).to_string();
    let mut lines = head_str.lines();
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let path = parts.next().unwrap_or("/").split('?').next().unwrap_or("/");

    let mut origin: Option<String> = None;
    let mut auth_header: Option<String> = None;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("origin") {
                origin = Some(v.trim().to_string());
            } else if k.trim().eq_ignore_ascii_case("authorization") {
                auth_header = Some(v.trim().to_string());
            }
        }
    }

    if !origem_permitida(origin.as_deref()) {
        responder_json(&mut stream, 403, "*", r#"{"erro":"Origem não autorizada"}"#).await?;
        return Ok(());
    }

    let allow_origin = origin.as_deref().unwrap_or("*");
    if method.eq_ignore_ascii_case("OPTIONS") {
        responder_cors_preflight(&mut stream, allow_origin).await?;
        return Ok(());
    }

    let expected = state.token.read().await.clone();
    let token_valido = auth_header
        .as_deref()
        .and_then(|h| h.strip_prefix("Bearer "))
        .map(str::trim)
        == Some(expected.as_str());
    if !token_valido {
        responder_json(
            &mut stream,
            401,
            allow_origin,
            r#"{"erro":"Token de pareamento inválido ou ausente"}"#,
        )
        .await?;
        return Ok(());
    }

    let body_bytes = &buf[hend..buf.len().min(hend + content_length)];
    let body_str = String::from_utf8_lossy(body_bytes);

    let (status, json_body) = match (method, path) {
        ("GET", "/v1/health") => (
            200,
            serde_json::json!({
                "ok": true,
                "version": env!("CARGO_PKG_VERSION"),
                "raiz_biblioteca": library_manager.raiz().to_string_lossy(),
            })
            .to_string(),
        ),
        ("GET", "/v1/library/series") => {
            match crate::library_listar_obras_resumo(db.clone(), library_manager.clone()).await {
                Ok(obras) => {
                    let resumo: Vec<_> = obras
                        .into_iter()
                        .map(|o| {
                            serde_json::json!({
                                "id": o.obra.id.to_string(),
                                "titulo": o.obra.titulo,
                                "total_capitulos": o.total_capitulos,
                            })
                        })
                        .collect();
                    (200, serde_json::json!({ "obras": resumo }).to_string())
                }
                Err(e) => (500, serde_json::json!({ "erro": e }).to_string()),
            }
        }
        ("POST", "/v1/import/discover") => {
            #[derive(Deserialize)]
            struct ReqDiscover {
                url_obra: String,
                html: Option<String>,
                idioma_preferido: Option<String>,
            }
            match serde_json::from_str::<ReqDiscover>(&body_str) {
                Ok(req) => match crate::source_descobrir_por_link(
                    library_manager.clone(),
                    req.url_obra,
                    req.html,
                    req.idioma_preferido,
                )
                .await
                {
                    Ok(res) => (
                        200,
                        serde_json::to_string(&res).unwrap_or_else(|_| "{}".to_string()),
                    ),
                    Err(e) => (422, serde_json::json!({ "erro": e }).to_string()),
                },
                Err(e) => (
                    400,
                    serde_json::json!({ "erro": format!("JSON inválido: {}", e) }).to_string(),
                ),
            }
        }
        ("POST", "/v1/import/chapter") => {
            #[derive(Deserialize)]
            struct ReqChapter {
                obra_titulo: Option<String>,
                numero_capitulo: Option<i32>,
                url_capitulo: Option<String>,
                html: Option<String>,
                #[serde(default)]
                urls_imagens: Vec<String>,
                obra_id_destino: Option<String>,
            }
            match serde_json::from_str::<ReqChapter>(&body_str) {
                Ok(req) => {
                    let entrada = EntradaImportacao {
                        obra_titulo: req.obra_titulo.unwrap_or_default(),
                        numero_capitulo: req.numero_capitulo.unwrap_or(1),
                        url: req.url_capitulo,
                        html: req.html,
                        urls_ordenadas: req.urls_imagens,
                        obra_id_destino: req.obra_id_destino,
                    };
                    match crate::source_importar_extrator(
                        db.clone(),
                        library_manager.clone(),
                        entrada,
                    )
                    .await
                    {
                        Ok(res) => (
                            200,
                            serde_json::to_string(&res).unwrap_or_else(|_| "{}".to_string()),
                        ),
                        Err(e) => (422, serde_json::json!({ "erro": e }).to_string()),
                    }
                }
                Err(e) => (
                    400,
                    serde_json::json!({ "erro": format!("JSON inválido: {}", e) }).to_string(),
                ),
            }
        }
        ("POST", "/v1/ai/learn") => {
            #[derive(Deserialize)]
            struct ReqLearn {
                url_obra: String,
                html_obra: Option<String>,
                url_capitulo: String,
                html_capitulo: Option<String>,
            }
            match serde_json::from_str::<ReqLearn>(&body_str) {
                Ok(req) => match GerenciadorConectores::aprender_de_sessao(
                    library_manager.raiz(),
                    EntradaAprendizadoSessao {
                        url_obra: &req.url_obra,
                        html_obra: req.html_obra.as_deref(),
                        url_capitulo: &req.url_capitulo,
                        html_capitulo: req.html_capitulo.as_deref(),
                        passos_descoberta: Vec::new(),
                    },
                ) {
                    Ok(cfg) => (
                        200,
                        serde_json::to_string(&cfg).unwrap_or_else(|_| "{}".to_string()),
                    ),
                    Err(e) => (422, serde_json::json!({ "erro": e.to_string() }).to_string()),
                },
                Err(e) => (
                    400,
                    serde_json::json!({ "erro": format!("JSON inválido: {}", e) }).to_string(),
                ),
            }
        }
        _ => (404, r#"{"erro":"Rota não encontrada"}"#.to_string()),
    };

    responder_json(&mut stream, status, allow_origin, &json_body).await
}

async fn responder_cors_preflight(stream: &mut TcpStream, allow_origin: &str) -> Result<(), String> {
    let resp = format!(
        "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: {}\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Authorization, Content-Type\r\nAccess-Control-Max-Age: 600\r\nConnection: close\r\n\r\n",
        allow_origin
    );
    stream
        .write_all(resp.as_bytes())
        .await
        .map_err(|e| e.to_string())
}

async fn responder_json(
    stream: &mut TcpStream,
    status: u16,
    allow_origin: &str,
    body: &str,
) -> Result<(), String> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        413 => "Payload Too Large",
        422 => "Unprocessable Entity",
        _ => "Internal Server Error",
    };
    let resp = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status,
        reason,
        allow_origin,
        body.len(),
        body
    );
    stream
        .write_all(resp.as_bytes())
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn ponte_valida_token_origem_e_rotaciona_chave() {
        let base = std::env::temp_dir().join(format!(
            "mam_bridge_test_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(base.join("System")).unwrap();
        let db = Arc::new(
            Database::abrir(base.join("System/database.db"), base.clone())
                .await
                .unwrap(),
        );
        let lm = Arc::new(LibraryManager::nova(db.clone(), base.clone()));
        let state = iniciar_ponte_local(db, lm).unwrap();
        let info = state.info().await;
        assert!(info.porta > 0);
        assert!(info.token.len() >= 16);

        // 1. Sem token -> 401
        let mut s1 = TcpStream::connect(("127.0.0.1", info.porta)).await.unwrap();
        s1.write_all(b"GET /v1/health HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            .await
            .unwrap();
        let mut r1 = String::new();
        s1.read_to_string(&mut r1).await.unwrap();
        assert!(r1.starts_with("HTTP/1.1 401"));

        // 2. Origem web comum -> 403
        let mut s2 = TcpStream::connect(("127.0.0.1", info.porta)).await.unwrap();
        let req2 = format!(
            "GET /v1/health HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: https://malicioso.exemplo\r\nAuthorization: Bearer {}\r\n\r\n",
            info.token
        );
        s2.write_all(req2.as_bytes()).await.unwrap();
        let mut r2 = String::new();
        s2.read_to_string(&mut r2).await.unwrap();
        assert!(r2.starts_with("HTTP/1.1 403"));

        // 3. Token válido + chrome-extension:// -> 200
        let mut s3 = TcpStream::connect(("127.0.0.1", info.porta)).await.unwrap();
        let req3 = format!(
            "GET /v1/health HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: chrome-extension://abcdef\r\nAuthorization: Bearer {}\r\n\r\n",
            info.token
        );
        s3.write_all(req3.as_bytes()).await.unwrap();
        let mut r3 = String::new();
        s3.read_to_string(&mut r3).await.unwrap();
        assert!(r3.starts_with("HTTP/1.1 200"));
        assert!(r3.contains("\"ok\":true"));

        // 4. Rotacionar token
        let novo = state.rotacionar_token().await.unwrap();
        assert_ne!(novo.token, info.token);

        let _ = std::fs::remove_dir_all(&base);
    }
}
