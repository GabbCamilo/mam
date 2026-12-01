//! Controles de Segurança para Descoberta Externa:
//! - Proteção SSRF (bloqueio de loopback, redes privadas, link-local e esquemas não-HTTP)
//! - Limite de redirecionamentos HTTP
//! - Validação de MIME type e tamanho máximo de payload
//! - Sanitização de segredos/credenciais em logs

use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs};
use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::{Client, Url};

use crate::SourceError;

/// Limite padrão de tamanho de resposta JSON/HTML de descoberta (10 MiB).
pub const MAX_BYTES_RESPOSTA_DESCOBERTA: u64 = 10 * 1024 * 1024;
/// Limite máximo de redirecionamentos HTTP permitidos em descoberta externa.
pub const MAX_REDIRECIONAMENTOS_HTTP: usize = 5;

fn ip_v4_proibido(ip: Ipv4Addr) -> bool {
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.octets()[0] == 0
        || (ip.octets()[0] == 100 && (ip.octets()[1] & 0b1100_0000) == 64) // CGNAT 100.64.0.0/10
}

fn ip_proibido(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => ip_v4_proibido(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return ip_v4_proibido(v4);
            }
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xfe00) == 0xfc00 // fc00::/7 (ULA)
                || (v6.segments()[0] & 0xffc0) == 0xfe80 // fe80::/10 (link-local)
        }
    }
}

/// Valida uma URL externa contra SSRF (esquema, credenciais embutidas, hosts locais e IPs privados).
pub fn validar_url_externa_ssrf(url_str: &str) -> Result<Url, SourceError> {
    let url = Url::parse(url_str.trim())
        .map_err(|e| SourceError::Operacao(format!("URL externa inválida: {e}")))?;

    match url.scheme() {
        "http" | "https" => {}
        outro => {
            return Err(SourceError::Operacao(format!(
                "Esquema não permitido em descoberta externa: {outro}"
            )));
        }
    }

    if !url.username().is_empty() || url.password().is_some() {
        return Err(SourceError::Operacao(
            "URL externa com credenciais embutidas não é permitida.".to_string(),
        ));
    }

    let host = url
        .host_str()
        .ok_or_else(|| SourceError::Operacao("URL externa sem host.".to_string()))?
        .to_ascii_lowercase();

    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
    {
        return Err(SourceError::Operacao(format!(
            "Host local/interno bloqueado por política SSRF: {host}"
        )));
    }

    let host_sem_colchetes = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = host_sem_colchetes.parse::<IpAddr>() {
        if ip_proibido(ip) {
            return Err(SourceError::Operacao(format!(
                "Endereço IP privado/loopback bloqueado por política SSRF: {ip}"
            )));
        }
    }

    Ok(url)
}

/// Valida URL externa contra SSRF incluindo resolução DNS prévia para mitigar DNS rebinding.
pub fn validar_url_externa_ssrf_com_dns(url_str: &str) -> Result<Url, SourceError> {
    let url = validar_url_externa_ssrf(url_str)?;
    let host = url
        .host_str()
        .ok_or_else(|| SourceError::Operacao("URL externa sem host.".to_string()))?;
    let porta = url.port_or_known_default().unwrap_or(443);
    if let Ok(addrs) = (host, porta).to_socket_addrs() {
        for addr in addrs {
            if ip_proibido(addr.ip()) {
                return Err(SourceError::Operacao(format!(
                    "Destino DNS privado/loopback bloqueado por política SSRF: {} -> {}",
                    host,
                    addr.ip()
                )));
            }
        }
    }
    Ok(url)
}

/// Exige HTTPS estrito além da validação SSRF (usado em atualização de manifestos/conectores).
pub fn validar_url_https_obrigatoria(url_str: &str) -> Result<Url, SourceError> {
    let url = validar_url_externa_ssrf(url_str)?;
    if url.scheme() != "https" {
        return Err(SourceError::Operacao(format!(
            "HTTPS obrigatório para esta operação (recebido: {})",
            url.scheme()
        )));
    }
    Ok(url)
}

/// Cria cliente HTTP seguro com política de redirecionamentos limitada e timeout explícito.
pub fn criar_cliente_http_seguro(timeout_segundos: u64) -> Client {
    Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36")
        .redirect(Policy::limited(MAX_REDIRECIONAMENTOS_HTTP))
        .timeout(Duration::from_secs(timeout_segundos))
        .build()
        .unwrap_or_else(|_| Client::new())
}

/// Valida Content-Type (MIME) e Content-Length contra limites seguros.
pub fn validar_resposta_http(
    content_type: Option<&str>,
    content_length: Option<u64>,
    max_bytes: u64,
    mimes_aceitos: &[&str],
) -> Result<(), SourceError> {
    if let Some(len) = content_length {
        if len > max_bytes {
            return Err(SourceError::Operacao(format!(
                "Resposta HTTP excede o tamanho máximo permitido ({len} > {max_bytes} bytes)."
            )));
        }
    }
    if !mimes_aceitos.is_empty() {
        if let Some(ct) = content_type {
            let ct_norm = ct.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
            let permitido = mimes_aceitos
                .iter()
                .any(|m| ct_norm == m.to_ascii_lowercase() || ct_norm.starts_with(&m.to_ascii_lowercase()));
            if !permitido {
                return Err(SourceError::Operacao(format!(
                    "Tipo MIME não permitido na resposta: {ct_norm}"
                )));
            }
        }
    }
    Ok(())
}

/// Sanitiza segredos comuns (tokens, chaves de API, senhas em URL/query) antes de gravar em logs.
pub fn sanitizar_log(texto: &str) -> String {
    let mut out = String::with_capacity(texto.len());
    for parte in texto.split_inclusive(&['&', '?', ' ', '\n'][..]) {
        let lower = parte.to_ascii_lowercase();
        let eh_segredo = ["token=", "api_key=", "apikey=", "key=", "secret=", "password=", "auth="]
            .iter()
            .any(|p| lower.starts_with(p));
        if eh_segredo {
            if let Some((chave, resto)) = parte.split_once('=') {
                let delim = resto
                    .chars()
                    .last()
                    .filter(|c| matches!(c, '&' | '?' | ' ' | '\n'))
                    .map(|c| c.to_string())
                    .unwrap_or_default();
                out.push_str(chave);
                out.push_str("=[REDACTED]");
                out.push_str(&delim);
                continue;
            }
        }
        out.push_str(parte);
    }
    out
}

/// Registra evento de segurança sanitizado em `MAM_LIBRARY/System/security_audit.log`
/// com rotação automática ao atingir 5 MiB.
pub fn registrar_evento_seguranca(raiz_biblioteca: &std::path::Path, categoria: &str, detalhe: &str) {
    use std::io::Write;

    let dir_sys = raiz_biblioteca.join("System");
    if std::fs::create_dir_all(&dir_sys).is_err() {
        return;
    }
    let log_path = dir_sys.join("security_audit.log");
    const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;
    if let Ok(meta) = std::fs::metadata(&log_path) {
        if meta.len() >= MAX_LOG_BYTES {
            let backup = dir_sys.join("security_audit.log.1");
            let _ = std::fs::rename(&log_path, backup);
        }
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
    {
        let ts = chrono::Utc::now().to_rfc3339();
        let linha = serde_json::json!({
            "timestamp": ts,
            "categoria": categoria,
            "detalhe": sanitizar_log(detalhe),
        });
        let _ = writeln!(file, "{linha}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bloqueia_ssrf_loopback_privado_metadata_e_esquemas() {
        assert!(validar_url_externa_ssrf("http://127.0.0.1:8080/api").is_err());
        assert!(validar_url_externa_ssrf("http://localhost/admin").is_err());
        assert!(validar_url_externa_ssrf("http://10.0.0.5/internal").is_err());
        assert!(validar_url_externa_ssrf("http://192.168.1.1/router").is_err());
        assert!(validar_url_externa_ssrf("http://169.254.169.254/latest/meta-data").is_err());
        assert!(validar_url_externa_ssrf("http://[::1]/").is_err());
        assert!(validar_url_externa_ssrf("file:///etc/passwd").is_err());
        assert!(validar_url_externa_ssrf("https://user:pass@api.mangadex.org/manga").is_err());

        assert!(validar_url_externa_ssrf("https://api.mangadex.org/manga").is_ok());
    }

    #[test]
    fn valida_mime_tamanho_e_sanitiza_logs() {
        assert!(validar_resposta_http(
            Some("application/json; charset=utf-8"),
            Some(2048),
            MAX_BYTES_RESPOSTA_DESCOBERTA,
            &["application/json", "text/plain"],
        )
        .is_ok());

        assert!(validar_resposta_http(
            Some("application/x-msdownload"),
            Some(1024),
            MAX_BYTES_RESPOSTA_DESCOBERTA,
            &["application/json"],
        )
        .is_err());

        assert!(validar_resposta_http(
            Some("application/json"),
            Some(MAX_BYTES_RESPOSTA_DESCOBERTA + 1),
            MAX_BYTES_RESPOSTA_DESCOBERTA,
            &["application/json"],
        )
        .is_err());

        let log = sanitizar_log("GET https://api.exemplo/busca?q=manga&token=abc123&api_key=xyz999");
        assert!(log.contains("token=[REDACTED]"));
        assert!(log.contains("api_key=[REDACTED]"));
        assert!(!log.contains("abc123"));
        assert!(!log.contains("xyz999"));
    }

    #[test]
    fn exige_https_e_registra_evento_seguranca_sanitizado() {
        assert!(validar_url_https_obrigatoria("http://exemplo.org/manifest.json").is_err());
        assert!(validar_url_https_obrigatoria("https://127.0.0.1/manifest.json").is_err());
        assert!(validar_url_https_obrigatoria("https://exemplo.org/manifest.json").is_ok());

        let temp = std::env::temp_dir().join(format!("mam_test_sec_log_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp).unwrap();
        registrar_evento_seguranca(
            &temp,
            "ssrf_bloqueado",
            "Bloqueado acesso com token=segredo123",
        );
        let conteudo = std::fs::read_to_string(temp.join("System/security_audit.log")).unwrap();
        assert!(conteudo.contains("ssrf_bloqueado"));
        assert!(conteudo.contains("token=[REDACTED]"));
        assert!(!conteudo.contains("segredo123"));
        let _ = std::fs::remove_dir_all(&temp);
    }
}
