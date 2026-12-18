use std::sync::Mutex;
use std::time::Duration;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use crate::models::{DeviceCodeStartResponse, MicrosoftAccount};

const USER_AGENT: &str = "VoidCraftLauncher/1.0.0";

/// Azure Application (Client) ID embutido no VoidCraft Launcher.
pub const DEFAULT_AZURE_CLIENT_ID: &str = "120be252-b559-44cf-b5f4-748c59c75d36";

pub fn effective_client_id(config_client_id: &str) -> &str {
    let trimmed = config_client_id.trim();
    if !trimmed.is_empty() {
        return trimmed;
    }
    let from_env = option_env!("VOIDCRAFT_AZURE_CLIENT_ID").unwrap_or("").trim();
    if !from_env.is_empty() {
        return from_env;
    }
    DEFAULT_AZURE_CLIENT_ID.trim()
}

#[derive(Default)]
pub struct AuthLoginState(pub Mutex<Option<oneshot::Sender<()>>>);

pub fn cancel_browser_login(state: &AuthLoginState) {
    if let Ok(mut guard) = state.0.lock() {
        if let Some(tx) = guard.take() {
            let _ = tx.send(());
        }
    }
}

#[derive(Debug, Deserialize)]
struct MsDeviceCodeApiResp {
    user_code: String,
    device_code: String,
    verification_uri: String,
    expires_in: u64,
    interval: Option<u64>,
    message: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct MsTokenResp {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: i64,
}

#[derive(Debug, Deserialize)]
struct MsTokenErrResp {
    error: String,
    error_description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DeviceLoginPollResult {
    pub status: String, // "pending" | "slow_down" | "authorized" | "expired" | "error"
    pub account: Option<MicrosoftAccount>,
    pub message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct XblResp {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims")]
    display_claims: XblDisplayClaims,
}

#[derive(Debug, Deserialize)]
struct XblDisplayClaims {
    xui: Vec<XblXui>,
}

#[derive(Debug, Deserialize)]
struct XblXui {
    uhs: String,
}

#[derive(Debug, Deserialize)]
struct XstsErrResp {
    #[serde(rename = "XErr")]
    xerr: Option<u64>,
    #[serde(rename = "Message")]
    message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct McAuthResp {
    access_token: String,
    expires_in: i64,
}

#[derive(Debug, Deserialize)]
struct McEntitlementsResp {
    items: Vec<McEntitlementItem>,
}

#[derive(Debug, Deserialize)]
struct McEntitlementItem {
    name: String,
}

#[derive(Debug, Deserialize)]
struct McProfileResp {
    id: String,
    name: String,
    #[serde(default)]
    skins: Vec<McSkin>,
}

#[derive(Debug, Deserialize)]
struct McSkin {
    state: String,
    url: String,
}

fn http_client() -> Result<Client, String> {
    Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| format!("Falha ao inicializar cliente HTTP: {e}"))
}

pub async fn start_device_login(client_id: &str) -> Result<DeviceCodeStartResponse, String> {
    let cid = effective_client_id(client_id);
    if cid.is_empty() {
        return Err("Azure Client ID não configurado.".to_string());
    }

    let client = http_client()?;
    let resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode")
        .form(&[
            ("client_id", cid),
            ("scope", "XboxLive.signin offline_access"),
        ])
        .send()
        .await
        .map_err(|e| format!("Erro de rede ao iniciar login Microsoft: {e}"))?;

    if !resp.status().is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("Falha ao solicitar código Microsoft: {txt}"));
    }

    let data: MsDeviceCodeApiResp = resp
        .json()
        .await
        .map_err(|e| format!("Resposta inválida da Microsoft: {e}"))?;

    Ok(DeviceCodeStartResponse {
        user_code: data.user_code,
        device_code: data.device_code,
        verification_uri: data.verification_uri,
        expires_in: data.expires_in,
        interval: data.interval.unwrap_or(5),
        message: data
            .message
            .unwrap_or_else(|| "Acesse o link e digite o código informado.".to_string()),
    })
}

pub async fn poll_device_login_step(
    client_id: &str,
    device_code: &str,
) -> Result<DeviceLoginPollResult, String> {
    let cid = effective_client_id(client_id);
    let client = http_client()?;

    let resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
        .form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", cid),
            ("device_code", device_code),
        ])
        .send()
        .await
        .map_err(|e| format!("Erro de conexão ao consultar token Microsoft: {e}"))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        if let Ok(err) = serde_json::from_str::<MsTokenErrResp>(&body) {
            return match err.error.as_str() {
                "authorization_pending" => Ok(DeviceLoginPollResult {
                    status: "pending".to_string(),
                    account: None,
                    message: None,
                }),
                "slow_down" => Ok(DeviceLoginPollResult {
                    status: "slow_down".to_string(),
                    account: None,
                    message: None,
                }),
                "expired_token" => Ok(DeviceLoginPollResult {
                    status: "expired".to_string(),
                    account: None,
                    message: Some("O código expirou. Gere um novo código.".to_string()),
                }),
                _ => Ok(DeviceLoginPollResult {
                    status: "error".to_string(),
                    account: None,
                    message: Some(
                        err.error_description
                            .unwrap_or_else(|| format!("Erro OAuth: {}", err.error)),
                    ),
                }),
            };
        }
        return Ok(DeviceLoginPollResult {
            status: "error".to_string(),
            account: None,
            message: Some(format!("Erro ao autenticar com Microsoft: {body}")),
        });
    }

    let token_data: MsTokenResp = resp
        .json()
        .await
        .map_err(|e| format!("Resposta OAuth inválida: {e}"))?;

    let refresh = token_data.refresh_token.unwrap_or_default();
    let account = complete_minecraft_auth_chain(&client, &token_data.access_token, &refresh).await?;

    Ok(DeviceLoginPollResult {
        status: "authorized".to_string(),
        account: Some(account),
        message: Some("Conta original autenticada com sucesso!".to_string()),
    })
}

pub async fn refresh_microsoft_account(
    client_id: &str,
    refresh_token: &str,
) -> Result<MicrosoftAccount, String> {
    let cid = effective_client_id(client_id);
    if cid.is_empty() {
        return Err("Azure Client ID não configurado.".to_string());
    }
    if refresh_token.trim().is_empty() {
        return Err("Refresh token ausente; faça login novamente.".to_string());
    }

    let client = http_client()?;
    let resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
        .form(&[
            ("client_id", cid),
            ("refresh_token", refresh_token),
            ("grant_type", "refresh_token"),
            ("scope", "XboxLive.signin offline_access"),
        ])
        .send()
        .await
        .map_err(|e| format!("Erro de rede ao renovar sessão Microsoft: {e}"))?;

    if !resp.status().is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("Sessão expirada; entre novamente na conta Microsoft. ({txt})"));
    }

    let token_data: MsTokenResp = resp
        .json()
        .await
        .map_err(|e| format!("Resposta inválida ao renovar token: {e}"))?;
    let next_refresh = token_data
        .refresh_token
        .unwrap_or_else(|| refresh_token.to_string());

    complete_minecraft_auth_chain(&client, &token_data.access_token, &next_refresh).await
}

async fn complete_minecraft_auth_chain(
    client: &Client,
    ms_access_token: &str,
    refresh_token: &str,
) -> Result<MicrosoftAccount, String> {
    // 1. Xbox Live Authenticate
    let xbl_body = json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={}", ms_access_token)
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT"
    });

    let xbl_resp = client
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .json(&xbl_body)
        .send()
        .await
        .map_err(|e| format!("Erro ao autenticar no Xbox Live: {e}"))?;

    if !xbl_resp.status().is_success() {
        let txt = xbl_resp.text().await.unwrap_or_default();
        return Err(format!("Falha no Xbox Live: {txt}"));
    }

    let xbl_data: XblResp = xbl_resp
        .json()
        .await
        .map_err(|e| format!("Resposta Xbox Live inválida: {e}"))?;
    let uhs = xbl_data
        .display_claims
        .xui
        .first()
        .map(|x| x.uhs.clone())
        .ok_or_else(|| "User hash (uhs) ausente na resposta do Xbox Live.".to_string())?;

    // 2. XSTS Authorize
    let xsts_body = json!({
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbl_data.token]
        },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT"
    });

    let xsts_resp = client
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .json(&xsts_body)
        .send()
        .await
        .map_err(|e| format!("Erro ao obter autorização XSTS: {e}"))?;

    if !xsts_resp.status().is_success() {
        let txt = xsts_resp.text().await.unwrap_or_default();
        if let Ok(err) = serde_json::from_str::<XstsErrResp>(&txt) {
            let reason = match err.xerr {
                Some(2148916233) => "Esta conta Microsoft não possui um perfil Xbox. Crie um perfil Xbox primeiro.",
                Some(2148916235) => "O Xbox Live não está disponível no país/região desta conta.",
                Some(2148916238) => "Conta de menor de idade precisa estar em uma Família Microsoft para autorizar.",
                _ => err.message.as_deref().unwrap_or("Erro desconhecido no XSTS."),
            };
            return Err(format!("XSTS bloqueou o login: {reason}"));
        }
        return Err(format!("Falha XSTS: {txt}"));
    }

    let xsts_data: XblResp = xsts_resp
        .json()
        .await
        .map_err(|e| format!("Resposta XSTS inválida: {e}"))?;

    // 3. Minecraft Services Login with Xbox
    let mc_login_body = json!({
        "identityToken": format!("XBL3.0 x={};{}", uhs, xsts_data.token)
    });

    let mc_resp = client
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&mc_login_body)
        .send()
        .await
        .map_err(|e| format!("Erro ao conectar em api.minecraftservices.com: {e}"))?;

    let mc_status = mc_resp.status();
    if !mc_status.is_success() {
        let txt = mc_resp.text().await.unwrap_or_default();
        if mc_status.as_u16() == 403 || txt.contains("Invalid app registration") {
            return Err(
                "Erro 403 (Invalid app registration): Seu Azure Client ID ainda não foi aprovado pela Mojang/Microsoft para acessar a API do Minecraft (aka.ms/AppRegInfo). Envie o formulário oficial de aprovação do Client ID."
                    .to_string(),
            );
        }
        return Err(format!("Falha no login Minecraft Services ({mc_status}): {txt}"));
    }

    let mc_auth: McAuthResp = mc_resp
        .json()
        .await
        .map_err(|e| format!("Resposta Minecraft Services inválida: {e}"))?;

    // 4. Verify Minecraft Java Ownership (Entitlements)
    let ent_resp = client
        .get("https://api.minecraftservices.com/entitlements/mcstore")
        .bearer_auth(&mc_auth.access_token)
        .send()
        .await
        .map_err(|e| format!("Erro ao verificar posse do Minecraft: {e}"))?;

    if !ent_resp.status().is_success() {
        return Err("Não foi possível verificar se a conta possui Minecraft original.".to_string());
    }

    let entitlements: McEntitlementsResp = ent_resp
        .json()
        .await
        .map_err(|e| format!("Resposta de entitlements inválida: {e}"))?;

    let owns_minecraft = entitlements
        .items
        .iter()
        .any(|i| i.name == "product_minecraft" || i.name == "game_minecraft");

    if !owns_minecraft {
        return Err("Esta conta Microsoft não possui uma licença original de Minecraft Java Edition.".to_string());
    }

    // 5. Fetch Minecraft Profile
    let profile_resp = client
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&mc_auth.access_token)
        .send()
        .await
        .map_err(|e| format!("Erro ao buscar perfil Minecraft: {e}"))?;

    if !profile_resp.status().is_success() {
        let txt = profile_resp.text().await.unwrap_or_default();
        return Err(format!(
            "Conta possui licença, mas não foi possível ler o perfil/nick do Minecraft: {txt}"
        ));
    }

    let profile: McProfileResp = profile_resp
        .json()
        .await
        .map_err(|e| format!("Perfil Minecraft inválido: {e}"))?;

    let active_skin = profile
        .skins
        .iter()
        .find(|s| s.state.eq_ignore_ascii_case("ACTIVE"))
        .or_else(|| profile.skins.first())
        .map(|s| s.url.clone());

    let expires_at = Utc::now().timestamp() + mc_auth.expires_in;

    Ok(MicrosoftAccount {
        uuid: profile.id,
        username: profile.name,
        access_token: mc_auth.access_token,
        refresh_token: refresh_token.to_string(),
        xuid: uhs,
        expires_at,
        skin_url: active_skin,
        owns_minecraft,
    })
}

pub fn generate_pkce_pair() -> (String, String) {
    let verifier = format!(
        "{}{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let digest = Sha256::digest(verifier.as_bytes());
    let challenge = URL_SAFE_NO_PAD.encode(digest);
    (verifier, challenge)
}

pub fn parse_oauth_callback_query(request_line: &str) -> (Option<String>, Option<String>, Option<String>) {
    let target = request_line.split_whitespace().nth(1).unwrap_or("");
    let query = match target.split_once('?') {
        Some((_, q)) => q,
        None => return (None, None, None),
    };

    let mut code = None;
    let mut state = None;
    let mut error = None;

    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            let decoded = urlencoding::decode(v)
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| v.to_string());
            match k {
                "code" => code = Some(decoded),
                "state" => state = Some(decoded),
                "error_description" => error = Some(decoded),
                "error" if error.is_none() => error = Some(decoded),
                _ => {}
            }
        }
    }

    (code, state, error)
}

async fn accept_oauth_callback(
    listener: &TcpListener,
) -> Result<(Option<String>, Option<String>, Option<String>), String> {
    loop {
        let (mut socket, _) = listener
            .accept()
            .await
            .map_err(|e| format!("Erro ao aceitar retorno OAuth: {e}"))?;

        let mut buf = [0u8; 8192];
        let n = socket
            .read(&mut buf)
            .await
            .map_err(|e| format!("Erro ao ler retorno OAuth: {e}"))?;
        let req_str = String::from_utf8_lossy(&buf[..n]);
        let first_line = req_str.lines().next().unwrap_or("");
        let path = first_line.split_whitespace().nth(1).unwrap_or("");

        if path.starts_with("/favicon.ico") {
            let _ = socket
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            continue;
        }

        let parsed = parse_oauth_callback_query(first_line);
        let ok = parsed.0.is_some();
        let body = if ok {
            "<!doctype html><html><body style='background:#05060c;color:#f4f5f8;font-family:monospace;display:flex;align-items:center;justify-content:center;height:100vh;margin:0'><div style='text-align:center;border:1px solid rgba(168,85,247,0.5);padding:28px 36px;border-radius:8px;background:rgba(16,12,28,0.9)'><h2 style='margin:0 0 8px;color:#e9d5ff'>Login Microsoft concluido!</h2><p style='margin:0;opacity:0.78'>Voce ja pode fechar esta aba e voltar para o VoidCraft Launcher.</p></div></body></html>"
        } else {
            "<!doctype html><html><body style='background:#05060c;color:#fca5a5;font-family:monospace;display:flex;align-items:center;justify-content:center;height:100vh;margin:0'><div style='text-align:center;border:1px solid rgba(248,113,113,0.4);padding:28px 36px;border-radius:8px'><h2 style='margin:0 0 8px'>Autenticacao cancelada ou recusada</h2><p style='margin:0;opacity:0.78'>Voce pode fechar esta aba.</p></div></body></html>"
        };

        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = socket.write_all(resp.as_bytes()).await;
        let _ = socket.shutdown().await;
        return Ok(parsed);
    }
}

pub async fn login_with_microsoft_browser(
    app: AppHandle,
    client_id: &str,
    login_state: &AuthLoginState,
) -> Result<MicrosoftAccount, String> {
    let cid = effective_client_id(client_id);
    if cid.is_empty() {
        return Err(
            "Azure Client ID não configurado no build do launcher."
                .to_string(),
        );
    }

    let v4_listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("Falha ao abrir servidor local de login: {e}"))?;
    let port = v4_listener
        .local_addr()
        .map_err(|e| format!("Falha ao obter porta local: {e}"))?
        .port();
    let v6_listener = TcpListener::bind(format!("[::1]:{port}")).await.ok();

    let redirect_uri = format!("http://localhost:{port}");
    let (code_verifier, code_challenge) = generate_pkce_pair();
    let expected_state = uuid::Uuid::new_v4().simple().to_string();

    let auth_url = format!(
        "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize?client_id={}&response_type=code&redirect_uri={}&response_mode=query&scope={}&state={}&code_challenge={}&code_challenge_method=S256",
        urlencoding::encode(cid),
        urlencoding::encode(&redirect_uri),
        urlencoding::encode("XboxLive.signin offline_access openid"),
        urlencoding::encode(&expected_state),
        urlencoding::encode(&code_challenge),
    );

    let (cancel_tx, cancel_rx) = oneshot::channel::<()>();
    {
        if let Ok(mut guard) = login_state.0.lock() {
            if let Some(prev) = guard.take() {
                let _ = prev.send(());
            }
            *guard = Some(cancel_tx);
        }
    }

    if let Err(e) = app.opener().open_url(&auth_url, None::<&str>) {
        if let Ok(mut guard) = login_state.0.lock() {
            guard.take();
        }
        return Err(format!("Não foi possível abrir o navegador para login: {e}"));
    }

    let callback_res = tokio::select! {
        res = accept_oauth_callback(&v4_listener) => res,
        res = async {
            if let Some(l) = v6_listener.as_ref() {
                accept_oauth_callback(l).await
            } else {
                std::future::pending().await
            }
        } => res,
        _ = cancel_rx => Err("Login cancelado pelo usuário.".to_string()),
        _ = tokio::time::sleep(Duration::from_secs(300)) => Err("Tempo limite de login excedido (5 min).".to_string()),
    };

    if let Ok(mut guard) = login_state.0.lock() {
        guard.take();
    }

    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.set_focus();
    }

    let (code_opt, state_opt, err_opt) = callback_res?;
    if let Some(err) = err_opt {
        return Err(format!("Microsoft recusou o login: {err}"));
    }

    let returned_state = state_opt.unwrap_or_default();
    if returned_state != expected_state {
        return Err("Estado OAuth inválido na resposta da Microsoft.".to_string());
    }

    let auth_code = code_opt.ok_or_else(|| "Código de autorização não recebido.".to_string())?;

    let client = http_client()?;
    let token_resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
        .form(&[
            ("client_id", cid),
            ("code", auth_code.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("grant_type", "authorization_code"),
            ("code_verifier", code_verifier.as_str()),
            ("scope", "XboxLive.signin offline_access"),
        ])
        .send()
        .await
        .map_err(|e| format!("Erro de rede ao trocar código Microsoft: {e}"))?;

    if !token_resp.status().is_success() {
        let txt = token_resp.text().await.unwrap_or_default();
        return Err(format!("Falha ao obter token Microsoft: {txt}"));
    }

    let token_data: MsTokenResp = token_resp
        .json()
        .await
        .map_err(|e| format!("Resposta OAuth inválida: {e}"))?;
    let refresh = token_data.refresh_token.unwrap_or_default();

    complete_minecraft_auth_chain(&client, &token_data.access_token, &refresh).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_pair_is_valid_rfc7636() {
        let (verifier, challenge) = generate_pkce_pair();
        assert!(verifier.len() >= 43 && verifier.len() <= 128);
        assert!(!challenge.contains('='));
        assert!(!challenge.contains('+'));
        assert!(!challenge.contains('/'));
        let expected = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        assert_eq!(challenge, expected);
    }

    #[test]
    fn oauth_callback_query_parses_code_and_state() {
        let (code, state, err) =
            parse_oauth_callback_query("GET /?code=M.C500_abc%2B123&state=xyz99 HTTP/1.1");
        assert_eq!(code.as_deref(), Some("M.C500_abc+123"));
        assert_eq!(state.as_deref(), Some("xyz99"));
        assert!(err.is_none());

        let (code2, _, err2) = parse_oauth_callback_query(
            "GET /?error=access_denied&error_description=User%20cancelled&state=abc HTTP/1.1",
        );
        assert!(code2.is_none());
        assert_eq!(err2.as_deref(), Some("User cancelled"));
    }

    #[test]
    fn effective_client_id_uses_embedded_default_when_config_empty() {
        assert_eq!(effective_client_id(""), "120be252-b559-44cf-b5f4-748c59c75d36");
        assert_eq!(effective_client_id("   "), "120be252-b559-44cf-b5f4-748c59c75d36");
        assert_eq!(effective_client_id("custom-override"), "custom-override");
    }
}
