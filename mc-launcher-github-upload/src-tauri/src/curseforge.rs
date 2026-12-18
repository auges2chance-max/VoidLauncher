use std::fs;
use std::path::Path;

use chrono::Utc;
use futures_util::StreamExt;
use reqwest::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::models::{
    AppConfig, InstallStoreModResponse, InstalledModRecord, Instance, StoreModItem, StoreModVersion,
};
use crate::storage;

const USER_AGENT: &str = "VoidCraftLauncher/1.0.0";
const CF_OFFICIAL_BASE: &str = "https://api.curseforge.com/v1";
const CF_MIRROR_BASE: &str = "https://api.curse.tools/v1/cf";

#[derive(Debug, Deserialize)]
struct CfSearchResp {
    data: Vec<CfModRaw>,
}

#[derive(Debug, Deserialize)]
struct CfModRaw {
    id: u64,
    name: String,
    slug: String,
    #[serde(default)]
    summary: String,
    #[serde(rename = "downloadCount", default)]
    download_count: u64,
    logo: Option<CfLogoRaw>,
    #[serde(default)]
    authors: Vec<CfAuthorRaw>,
    #[serde(default)]
    categories: Vec<CfCategoryRaw>,
    links: Option<CfLinksRaw>,
}

#[derive(Debug, Deserialize)]
struct CfLogoRaw {
    #[serde(rename = "thumbnailUrl")]
    thumbnail_url: Option<String>,
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CfAuthorRaw {
    name: String,
}

#[derive(Debug, Deserialize)]
struct CfCategoryRaw {
    name: String,
}

#[derive(Debug, Deserialize)]
struct CfLinksRaw {
    #[serde(rename = "websiteUrl")]
    website_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CfFilesResp {
    data: Vec<CfFileRaw>,
}

#[derive(Debug, Deserialize)]
struct CfSingleFileResp {
    data: CfFileRaw,
}

#[derive(Debug, Deserialize)]
struct CfFileRaw {
    id: u64,
    #[serde(rename = "displayName", default)]
    display_name: String,
    #[serde(rename = "fileName", default)]
    file_name: String,
    #[serde(rename = "releaseType", default)]
    release_type: u8,
    #[serde(rename = "fileDate", default)]
    file_date: String,
    #[serde(rename = "fileLength", default)]
    file_length: u64,
    #[serde(rename = "downloadUrl")]
    download_url: Option<String>,
    #[serde(rename = "gameVersions", default)]
    game_versions: Vec<String>,
}

fn client() -> Result<Client, String> {
    Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| format!("Falha ao inicializar cliente HTTP CurseForge: {e}"))
}

fn cf_base_and_key(api_key: Option<&str>) -> (&'static str, Option<&str>) {
    match api_key.map(str::trim).filter(|k| !k.is_empty()) {
        Some(key) => (CF_OFFICIAL_BASE, Some(key)),
        None => (CF_MIRROR_BASE, None),
    }
}

pub fn loader_to_cf_id(loader: &str) -> Option<u32> {
    match loader.trim().to_lowercase().as_str() {
        "forge" => Some(1),
        "fabric" => Some(4),
        "quilt" => Some(5),
        "neoforge" => Some(6),
        _ => None,
    }
}

fn sort_to_cf_field(sort: Option<&str>) -> u32 {
    match sort.unwrap_or("downloads") {
        "relevance" => 1,
        "updated" => 3,
        "popularity" => 2,
        _ => 6, // Total downloads
    }
}

pub fn build_cf_edge_url(file_id: u64, filename: &str) -> String {
    let high = file_id / 1000;
    let low = file_id % 1000;
    format!(
        "https://edge.forgecdn.net/files/{}/{}/{}",
        high,
        low,
        urlencoding::encode(filename)
    )
}

fn map_cf_release_type(t: u8) -> String {
    match t {
        1 => "release".to_string(),
        2 => "beta".to_string(),
        _ => "alpha".to_string(),
    }
}

fn extract_loaders_from_gvs(gvs: &[String]) -> (Vec<String>, Vec<String>) {
    let known_loaders = ["Fabric", "Forge", "NeoForge", "Quilt"];
    let mut loaders = Vec::new();
    let mut versions = Vec::new();
    for gv in gvs {
        if known_loaders.iter().any(|k| k.eq_ignore_ascii_case(gv)) {
            loaders.push(gv.to_lowercase());
        } else if gv != "Client" && gv != "Server" {
            versions.push(gv.clone());
        }
    }
    (versions, loaders)
}

pub async fn search_mods(
    query: &str,
    loader: Option<&str>,
    game_version: Option<&str>,
    sort: Option<&str>,
    limit: usize,
    api_key: Option<&str>,
) -> Result<Vec<StoreModItem>, String> {
    let http = client()?;
    let (base, key_opt) = cf_base_and_key(api_key);

    let mut params: Vec<(String, String)> = vec![
        ("gameId".to_string(), "432".to_string()),
        ("classId".to_string(), "6".to_string()),
        ("sortField".to_string(), sort_to_cf_field(sort).to_string()),
        ("sortOrder".to_string(), "desc".to_string()),
        ("pageSize".to_string(), limit.clamp(1, 25).to_string()),
    ];

    let q = query.trim();
    if !q.is_empty() {
        params.push(("searchFilter".to_string(), q.to_string()));
    }
    if let Some(gv) = game_version.map(str::trim).filter(|s| !s.is_empty()) {
        params.push(("gameVersion".to_string(), gv.to_string()));
    }
    if let Some(lid) = loader.and_then(loader_to_cf_id) {
        params.push(("modLoaderType".to_string(), lid.to_string()));
    }

    let mut req = http.get(format!("{base}/mods/search")).query(&params);
    if let Some(key) = key_opt {
        req = req.header("x-api-key", key);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Erro ao buscar mods no CurseForge: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("CurseForge retornou erro ({status}): {txt}"));
    }

    let parsed: CfSearchResp = resp
        .json()
        .await
        .map_err(|e| format!("Resposta inválida do CurseForge: {e}"))?;

    Ok(parsed
        .data
        .into_iter()
        .map(|m| {
            let icon_url = m
                .logo
                .as_ref()
                .and_then(|l| l.thumbnail_url.clone().or_else(|| l.url.clone()));
            let author = m
                .authors
                .first()
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "CurseForge".to_string());
            let website_url = m
                .links
                .and_then(|l| l.website_url)
                .unwrap_or_else(|| format!("https://www.curseforge.com/minecraft/mc-mods/{}", m.slug));
            StoreModItem {
                source: "curseforge".to_string(),
                id: m.id.to_string(),
                slug: m.slug,
                name: m.name,
                summary: m.summary,
                icon_url,
                downloads: m.download_count,
                author,
                categories: m.categories.into_iter().map(|c| c.name).collect(),
                website_url,
            }
        })
        .collect())
}

pub async fn list_mod_files(
    mod_id: &str,
    loader: Option<&str>,
    game_version: Option<&str>,
    api_key: Option<&str>,
) -> Result<Vec<StoreModVersion>, String> {
    let http = client()?;
    let (base, key_opt) = cf_base_and_key(api_key);

    let mut params: Vec<(String, String)> = vec![("pageSize".to_string(), "30".to_string())];
    if let Some(gv) = game_version.map(str::trim).filter(|s| !s.is_empty()) {
        params.push(("gameVersion".to_string(), gv.to_string()));
    }
    if let Some(lid) = loader.and_then(loader_to_cf_id) {
        params.push(("modLoaderType".to_string(), lid.to_string()));
    }

    let mut req = http
        .get(format!("{base}/mods/{}/files", mod_id.trim()))
        .query(&params);
    if let Some(key) = key_opt {
        req = req.header("x-api-key", key);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Erro ao listar arquivos no CurseForge: {e}"))?;

    if !resp.status().is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("CurseForge files retornou erro: {txt}"));
    }

    let parsed: CfFilesResp = resp
        .json()
        .await
        .map_err(|e| format!("JSON inválido de arquivos do CurseForge: {e}"))?;

    Ok(parsed
        .data
        .into_iter()
        .map(|f| {
            let (game_versions, loaders) = extract_loaders_from_gvs(&f.game_versions);
            let url = f
                .download_url
                .filter(|u| !u.trim().is_empty())
                .unwrap_or_else(|| build_cf_edge_url(f.id, &f.file_name));
            StoreModVersion {
                source: "curseforge".to_string(),
                version_id: f.id.to_string(),
                name: f.display_name.clone(),
                version_number: f.display_name,
                release_type: map_cf_release_type(f.release_type),
                game_versions,
                loaders,
                filename: f.file_name,
                download_url: Some(url),
                file_size: f.file_length,
                sha512: None,
                date_published: f.file_date,
            }
        })
        .collect())
}

async fn fetch_single_cf_file(
    mod_id: &str,
    file_id: &str,
    api_key: Option<&str>,
) -> Result<StoreModVersion, String> {
    let http = client()?;
    let (base, key_opt) = cf_base_and_key(api_key);
    let mut req = http.get(format!("{base}/mods/{}/files/{}", mod_id.trim(), file_id.trim()));
    if let Some(key) = key_opt {
        req = req.header("x-api-key", key);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("Erro ao buscar arquivo CurseForge: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("CurseForge retornou {} para arquivo {file_id}", resp.status()));
    }
    let parsed: CfSingleFileResp = resp
        .json()
        .await
        .map_err(|e| format!("JSON inválido do arquivo CurseForge: {e}"))?;
    let f = parsed.data;
    let (game_versions, loaders) = extract_loaders_from_gvs(&f.game_versions);
    let url = f
        .download_url
        .filter(|u| !u.trim().is_empty())
        .unwrap_or_else(|| build_cf_edge_url(f.id, &f.file_name));

    Ok(StoreModVersion {
        source: "curseforge".to_string(),
        version_id: f.id.to_string(),
        name: f.display_name.clone(),
        version_number: f.display_name,
        release_type: map_cf_release_type(f.release_type),
        game_versions,
        loaders,
        filename: f.file_name,
        download_url: Some(url),
        file_size: f.file_length,
        sha512: None,
        date_published: f.file_date,
    })
}

async fn download_jar_sha256(url: &str, dest: &Path) -> Result<String, String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Erro ao criar pasta mods: {e}"))?;
    }
    let http = client()?;
    let resp = http
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Erro ao baixar mod do CurseForge: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Download CurseForge falhou ({}): {url}", resp.status()));
    }

    let tmp = dest.with_extension("jar.part");
    let mut file = tokio::fs::File::create(&tmp)
        .await
        .map_err(|e| format!("Erro ao criar arquivo temporário: {e}"))?;
    let mut hasher = Sha256::new();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Erro no download CurseForge: {e}"))?;
        hasher.update(&bytes);
        file.write_all(&bytes)
            .await
            .map_err(|e| format!("Erro ao gravar arquivo: {e}"))?;
    }
    file.flush().await.map_err(|e| format!("Erro ao finalizar arquivo: {e}"))?;
    drop(file);

    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&tmp, dest).map_err(|e| format!("Erro ao salvar mod: {e}"))?;
    Ok(hex::encode(hasher.finalize()))
}

pub async fn install_curseforge_mod(
    instance: &Instance,
    mod_id: &str,
    slug: &str,
    mod_name: &str,
    file_id_opt: Option<&str>,
    config: &AppConfig,
) -> Result<InstallStoreModResponse, String> {
    let api_key = config.curseforge_api_key.as_deref();

    let chosen = match file_id_opt.map(str::trim).filter(|s| !s.is_empty()) {
        Some(fid) => fetch_single_cf_file(mod_id, fid, api_key).await?,
        None => {
            let files = list_mod_files(
                mod_id,
                Some(instance.loader.as_str()),
                Some(&instance.mc_version),
                api_key,
            )
            .await?;

            files
                .iter()
                .find(|f| f.release_type == "release")
                .or_else(|| files.iter().find(|f| f.release_type == "beta"))
                .or_else(|| files.first())
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "Nenhum arquivo compatível encontrado no CurseForge para '{}' ({} {}).",
                        mod_name,
                        instance.mc_version,
                        instance.loader.as_str()
                    )
                })?
        }
    };

    let url = chosen
        .download_url
        .as_deref()
        .ok_or_else(|| "URL de download ausente no CurseForge.".to_string())?;

    let mods_dir = storage::instance_mods_dir(config, &instance.id);
    fs::create_dir_all(&mods_dir).map_err(|e| format!("Erro ao criar pasta mods: {e}"))?;

    let mut lock = storage::load_instance_lockfile(config, &instance.id)?;
    let custom_key = format!("cf:{mod_id}");
    if let Some(old) = lock
        .mods
        .iter()
        .find(|m| m.source == "curseforge" && m.slug_or_custom_id == custom_key)
    {
        if old.filename != chosen.filename {
            let old_path = mods_dir.join(&old.filename);
            if old_path.exists() {
                let _ = fs::remove_file(old_path);
            }
        }
    }

    let dest = mods_dir.join(&chosen.filename);
    let sha256 = download_jar_sha256(url, &dest).await?;

    lock.mods
        .retain(|m| !(m.source == "curseforge" && m.slug_or_custom_id == custom_key));
    lock.mods.push(InstalledModRecord {
        id: format!("curseforge:{mod_id}"),
        name: mod_name.to_string(),
        source: "curseforge".to_string(),
        slug_or_custom_id: custom_key,
        project_id: Some(slug.to_string()),
        version_id: Some(chosen.version_id),
        version_number: chosen.version_number.clone(),
        filename: chosen.filename.clone(),
        sha512: None,
        sha256: Some(sha256),
        auto_update: false,
        installed_at: Utc::now().to_rfc3339(),
    });
    storage::save_instance_lockfile(config, &instance.id, &lock)?;

    Ok(InstallStoreModResponse {
        mod_name: mod_name.to_string(),
        filename: chosen.filename,
        version_number: chosen.version_number,
        source: "curseforge".to_string(),
        dependencies_installed: vec![],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cf_edge_url_formats_correctly() {
        let url = build_cf_edge_url(10377752, "geckolib-neoforge-1.21.11-5.4.7.jar");
        assert_eq!(
            url,
            "https://edge.forgecdn.net/files/10377/752/geckolib-neoforge-1.21.11-5.4.7.jar"
        );
    }

    #[test]
    fn backward_compat_config_deserializes_without_cf_key() {
        let json = r#"{
            "azure_client_id": "",
            "ram_mb": 4096,
            "jvm_args": "",
            "custom_java_path": null,
            "ai_hub_dir": "ai-mods-hub",
            "remote_manifest_url": null,
            "selected_instance_id": null,
            "data_dir": "data"
        }"#;
        let cfg: AppConfig = serde_json::from_str(json).expect("legacy config should deserialize");
        assert!(cfg.curseforge_api_key.is_none());
    }
}
