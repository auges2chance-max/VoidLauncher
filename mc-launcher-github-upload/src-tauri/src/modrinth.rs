use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use chrono::Utc;
use futures_util::StreamExt;
use reqwest::Client;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha512};
use tokio::io::AsyncWriteExt;

use crate::models::{
    AppConfig, InstallStoreModResponse, InstalledModRecord, Instance, ModrinthSearchHit,
    StoreModItem, StoreModVersion,
};
use crate::storage;

pub const MODRINTH_USER_AGENT: &str = "VoidCraftLauncher/1.0.0 (private-launcher)";

#[derive(Debug, Deserialize)]
struct SearchApiResponse {
    hits: Vec<SearchHitRaw>,
}

#[derive(Debug, Deserialize)]
struct SearchHitRaw {
    project_id: String,
    slug: String,
    title: String,
    description: String,
    icon_url: Option<String>,
    downloads: u64,
    author: String,
    #[serde(default)]
    categories: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthVersionApi {
    pub id: String,
    pub project_id: String,
    #[serde(default)]
    pub name: String,
    pub version_number: String,
    pub version_type: String,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub date_published: String,
    #[serde(default)]
    pub files: Vec<ModrinthFileApi>,
    #[serde(default)]
    pub dependencies: Vec<ModrinthDependencyApi>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthFileApi {
    pub hashes: HashMap<String, String>,
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthDependencyApi {
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    pub dependency_type: String,
}

#[derive(Debug, Clone)]
pub struct ResolvedModrinthFile {
    pub project_id: String,
    pub version_id: String,
    pub version_number: String,
    pub filename: String,
    pub url: String,
    pub sha512: Option<String>,
    pub required_project_deps: Vec<String>,
}

pub fn client() -> Result<Client, String> {
    Client::builder()
        .user_agent(MODRINTH_USER_AGENT)
        .build()
        .map_err(|e| format!("Falha ao criar cliente HTTP Modrinth: {e}"))
}

pub async fn search_mods(
    query: &str,
    loader: Option<&str>,
    game_version: Option<&str>,
    limit: usize,
) -> Result<Vec<ModrinthSearchHit>, String> {
    let client = client()?;
    let mut facets: Vec<Vec<String>> = vec![vec!["project_type:mod".to_string()]];

    if let Some(l) = loader {
        let trimmed = l.trim().to_lowercase();
        if !trimmed.is_empty() && trimmed != "vanilla" {
            facets.push(vec![format!("categories:{trimmed}")]);
        }
    }
    if let Some(v) = game_version {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            facets.push(vec![format!("versions:{trimmed}")]);
        }
    }

    let facets_json = serde_json::to_string(&facets).unwrap_or_else(|_| "[[\"project_type:mod\"]]".to_string());
    let url = format!(
        "https://api.modrinth.com/v2/search?query={}&facets={}&limit={}",
        urlencoding::encode(query.trim()),
        urlencoding::encode(&facets_json),
        limit.clamp(1, 30)
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Erro ao buscar no Modrinth: {e}"))?;

    if !resp.status().is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("Modrinth retornou erro: {txt}"));
    }

    let parsed: SearchApiResponse = resp
        .json()
        .await
        .map_err(|e| format!("JSON inválido do Modrinth: {e}"))?;

    Ok(parsed
        .hits
        .into_iter()
        .map(|h| ModrinthSearchHit {
            project_id: h.project_id,
            slug: h.slug,
            title: h.title,
            description: h.description,
            icon_url: h.icon_url,
            downloads: h.downloads,
            author: h.author,
            categories: h.categories,
        })
        .collect())
}

fn pick_best_from_versions(versions: Vec<ModrinthVersionApi>) -> Option<ResolvedModrinthFile> {
    let best = versions
        .iter()
        .find(|v| v.version_type == "release")
        .or_else(|| versions.iter().find(|v| v.version_type == "beta"))
        .or_else(|| versions.first())?
        .clone();

    let file = best
        .files
        .iter()
        .find(|f| f.primary && f.filename.ends_with(".jar"))
        .or_else(|| best.files.iter().find(|f| f.filename.ends_with(".jar")))
        .or_else(|| best.files.first())?
        .clone();

    let required_project_deps = best
        .dependencies
        .iter()
        .filter(|d| d.dependency_type == "required")
        .filter_map(|d| d.project_id.clone())
        .collect();

    Some(ResolvedModrinthFile {
        project_id: best.project_id,
        version_id: best.id,
        version_number: best.version_number,
        filename: file.filename,
        url: file.url,
        sha512: file.hashes.get("sha512").cloned(),
        required_project_deps,
    })
}

pub async fn fetch_best_version(
    slug_or_id: &str,
    loader: &str,
    game_version: &str,
    pinned_version: Option<&str>,
) -> Result<Option<ResolvedModrinthFile>, String> {
    let client = client()?;
    let loaders_json = serde_json::to_string(&vec![loader]).unwrap_or_default();
    let game_versions_json = serde_json::to_string(&vec![game_version]).unwrap_or_default();

    let url = format!(
        "https://api.modrinth.com/v2/project/{}/version?loaders={}&game_versions={}",
        urlencoding::encode(slug_or_id.trim()),
        urlencoding::encode(&loaders_json),
        urlencoding::encode(&game_versions_json)
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Erro ao consultar versões de '{slug_or_id}': {e}"))?;

    if resp.status().as_u16() == 404 {
        return Ok(None);
    }
    if !resp.status().is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("Erro Modrinth ao buscar '{slug_or_id}': {txt}"));
    }

    let mut versions: Vec<ModrinthVersionApi> = resp
        .json()
        .await
        .map_err(|e| format!("JSON inválido de versões do Modrinth: {e}"))?;

    if let Some(pin) = pinned_version {
        let p = pin.trim();
        if !p.is_empty() {
            versions.retain(|v| v.version_number == p || v.id == p);
        }
    }

    Ok(pick_best_from_versions(versions))
}

pub async fn check_batch_updates(
    hashes: &[String],
    loader: &str,
    game_version: &str,
) -> Result<HashMap<String, ResolvedModrinthFile>, String> {
    if hashes.is_empty() {
        return Ok(HashMap::new());
    }

    let client = client()?;
    let body = json!({
        "hashes": hashes,
        "algorithm": "sha512",
        "loaders": [loader],
        "game_versions": [game_version]
    });

    let resp = client
        .post("https://api.modrinth.com/v2/version_files/update")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Erro ao verificar updates em lote no Modrinth: {e}"))?;

    if !resp.status().is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("Modrinth batch update falhou: {txt}"));
    }

    let raw_map: HashMap<String, ModrinthVersionApi> = resp
        .json()
        .await
        .map_err(|e| format!("Resposta inválida de batch update Modrinth: {e}"))?;

    let mut out = HashMap::new();
    for (hash, ver) in raw_map {
        if let Some(resolved) = pick_best_from_versions(vec![ver]) {
            out.insert(hash, resolved);
        }
    }
    Ok(out)
}

pub async fn download_file_verified(
    url: &str,
    dest: &Path,
    expected_sha512: Option<&str>,
) -> Result<String, String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Erro ao criar diretório para download: {e}"))?;
    }

    let client = client()?;
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Falha ao baixar '{url}': {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Download falhou com status {}: {url}", resp.status()));
    }

    let tmp_dest = dest.with_extension("jar.part");
    let mut file = tokio::fs::File::create(&tmp_dest)
        .await
        .map_err(|e| format!("Erro ao criar arquivo temporário: {e}"))?;

    let mut hasher = Sha512::new();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Erro durante download: {e}"))?;
        hasher.update(&bytes);
        file.write_all(&bytes)
            .await
            .map_err(|e| format!("Erro ao gravar arquivo: {e}"))?;
    }
    file.flush()
        .await
        .map_err(|e| format!("Erro ao finalizar arquivo: {e}"))?;
    drop(file);

    let actual_sha512 = hex::encode(hasher.finalize());
    if let Some(expected) = expected_sha512 {
        if !expected.eq_ignore_ascii_case(&actual_sha512) {
            let _ = fs::remove_file(&tmp_dest);
            return Err(format!(
                "Hash SHA-512 incompatível ao baixar '{}'",
                dest.display()
            ));
        }
    }

    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&tmp_dest, dest)
        .map_err(|e| format!("Erro ao mover arquivo baixado: {e}"))?;

    Ok(actual_sha512)
}

pub async fn search_store_mods(
    query: &str,
    loader: Option<&str>,
    game_version: Option<&str>,
    sort: Option<&str>,
    limit: usize,
) -> Result<Vec<StoreModItem>, String> {
    let client = client()?;
    let mut facets: Vec<Vec<String>> = vec![vec!["project_type:mod".to_string()]];

    if let Some(l) = loader {
        let trimmed = l.trim().to_lowercase();
        if !trimmed.is_empty() && trimmed != "vanilla" {
            facets.push(vec![format!("categories:{trimmed}")]);
        }
    }
    if let Some(v) = game_version {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            facets.push(vec![format!("versions:{trimmed}")]);
        }
    }

    let index = match sort.unwrap_or("downloads") {
        "updated" => "updated",
        "relevance" => "relevance",
        _ => "downloads",
    };

    let facets_json =
        serde_json::to_string(&facets).unwrap_or_else(|_| "[[\"project_type:mod\"]]".to_string());
    let url = format!(
        "https://api.modrinth.com/v2/search?query={}&facets={}&index={}&limit={}",
        urlencoding::encode(query.trim()),
        urlencoding::encode(&facets_json),
        index,
        limit.clamp(1, 30)
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Erro ao buscar no Modrinth: {e}"))?;

    if !resp.status().is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("Modrinth retornou erro: {txt}"));
    }

    let parsed: SearchApiResponse = resp
        .json()
        .await
        .map_err(|e| format!("JSON inválido do Modrinth: {e}"))?;

    Ok(parsed
        .hits
        .into_iter()
        .map(|h| StoreModItem {
            source: "modrinth".to_string(),
            id: h.project_id,
            slug: h.slug.clone(),
            name: h.title,
            summary: h.description,
            icon_url: h.icon_url,
            downloads: h.downloads,
            author: h.author,
            categories: h.categories,
            website_url: format!("https://modrinth.com/mod/{}", h.slug),
        })
        .collect())
}

pub async fn list_project_versions(
    slug_or_id: &str,
    loader: Option<&str>,
    game_version: Option<&str>,
) -> Result<Vec<StoreModVersion>, String> {
    let client = client()?;
    let mut query_parts = Vec::new();
    if let Some(l) = loader.map(str::trim).filter(|s| !s.is_empty() && *s != "vanilla") {
        let loaders_json = serde_json::to_string(&vec![l]).unwrap_or_default();
        query_parts.push(format!("loaders={}", urlencoding::encode(&loaders_json)));
    }
    if let Some(gv) = game_version.map(str::trim).filter(|s| !s.is_empty()) {
        let gv_json = serde_json::to_string(&vec![gv]).unwrap_or_default();
        query_parts.push(format!("game_versions={}", urlencoding::encode(&gv_json)));
    }

    let qs = if query_parts.is_empty() {
        String::new()
    } else {
        format!("?{}", query_parts.join("&"))
    };

    let url = format!(
        "https://api.modrinth.com/v2/project/{}/version{}",
        urlencoding::encode(slug_or_id.trim()),
        qs
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Erro ao listar versões Modrinth: {e}"))?;

    if !resp.status().is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("Modrinth retornou erro ao listar versões: {txt}"));
    }

    let versions: Vec<ModrinthVersionApi> = resp
        .json()
        .await
        .map_err(|e| format!("JSON inválido de versões do Modrinth: {e}"))?;

    Ok(versions
        .into_iter()
        .filter_map(|v| {
            let file = v
                .files
                .iter()
                .find(|f| f.primary && f.filename.ends_with(".jar"))
                .or_else(|| v.files.iter().find(|f| f.filename.ends_with(".jar")))
                .or_else(|| v.files.first())?
                .clone();

            Some(StoreModVersion {
                source: "modrinth".to_string(),
                version_id: v.id,
                name: if v.name.trim().is_empty() {
                    v.version_number.clone()
                } else {
                    v.name
                },
                version_number: v.version_number,
                release_type: v.version_type,
                game_versions: v.game_versions,
                loaders: v.loaders,
                filename: file.filename,
                download_url: Some(file.url),
                file_size: file.size,
                sha512: file.hashes.get("sha512").cloned(),
                date_published: v.date_published,
            })
        })
        .take(30)
        .collect())
}

async fn fetch_specific_version(version_id: &str) -> Result<ResolvedModrinthFile, String> {
    let client = client()?;
    let url = format!(
        "https://api.modrinth.com/v2/version/{}",
        urlencoding::encode(version_id.trim())
    );
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Erro ao buscar versão Modrinth: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Modrinth retornou {} para versão {version_id}", resp.status()));
    }
    let ver: ModrinthVersionApi = resp
        .json()
        .await
        .map_err(|e| format!("JSON inválido da versão Modrinth: {e}"))?;
    pick_best_from_versions(vec![ver])
        .ok_or_else(|| "Nenhum arquivo .jar encontrado nessa versão do Modrinth.".to_string())
}

pub async fn install_modrinth_mod(
    instance: &Instance,
    slug_or_id: &str,
    mod_name: &str,
    version_id_opt: Option<&str>,
    config: &AppConfig,
) -> Result<InstallStoreModResponse, String> {
    let resolved = match version_id_opt.map(str::trim).filter(|s| !s.is_empty()) {
        Some(vid) => fetch_specific_version(vid).await?,
        None => fetch_best_version(
            slug_or_id,
            instance.loader.as_str(),
            &instance.mc_version,
            None,
        )
        .await?
        .ok_or_else(|| {
            format!(
                "Nenhuma versão compatível no Modrinth para '{}' ({} {}).",
                mod_name,
                instance.mc_version,
                instance.loader.as_str()
            )
        })?,
    };

    let mods_dir = storage::instance_mods_dir(config, &instance.id);
    fs::create_dir_all(&mods_dir).map_err(|e| format!("Erro ao criar pasta mods: {e}"))?;

    let mut lock = storage::load_instance_lockfile(config, &instance.id)?;
    if let Some(old) = lock
        .mods
        .iter()
        .find(|m| m.source == "modrinth" && m.slug_or_custom_id == slug_or_id)
    {
        if old.filename != resolved.filename {
            let old_path = mods_dir.join(&old.filename);
            if old_path.exists() {
                let _ = fs::remove_file(old_path);
            }
        }
    }

    let dest = mods_dir.join(&resolved.filename);
    let sha512 =
        download_file_verified(&resolved.url, &dest, resolved.sha512.as_deref()).await?;

    let mut installed_pids: HashSet<String> = lock
        .mods
        .iter()
        .filter_map(|m| m.project_id.clone())
        .collect();
    installed_pids.insert(resolved.project_id.clone());

    lock.mods
        .retain(|m| !(m.source == "modrinth" && m.slug_or_custom_id == slug_or_id));
    lock.mods.push(InstalledModRecord {
        id: format!("modrinth:{slug_or_id}"),
        name: mod_name.to_string(),
        source: "modrinth".to_string(),
        slug_or_custom_id: slug_or_id.to_string(),
        project_id: Some(resolved.project_id.clone()),
        version_id: Some(resolved.version_id.clone()),
        version_number: resolved.version_number.clone(),
        filename: resolved.filename.clone(),
        sha512: Some(sha512),
        sha256: None,
        auto_update: true,
        installed_at: Utc::now().to_rfc3339(),
    });

    let mut deps_installed = Vec::new();
    for dep_pid in resolved.required_project_deps {
        if installed_pids.contains(&dep_pid) {
            continue;
        }
        if let Ok(Some(dep_file)) =
            fetch_best_version(&dep_pid, instance.loader.as_str(), &instance.mc_version, None).await
        {
            let dep_dest = mods_dir.join(&dep_file.filename);
            if let Ok(dep_sha) =
                download_file_verified(&dep_file.url, &dep_dest, dep_file.sha512.as_deref()).await
            {
                installed_pids.insert(dep_file.project_id.clone());
                lock.mods.push(InstalledModRecord {
                    id: format!("modrinth-dep:{}", dep_file.project_id),
                    name: dep_file.filename.clone(),
                    source: "modrinth".to_string(),
                    slug_or_custom_id: dep_file.project_id.clone(),
                    project_id: Some(dep_file.project_id),
                    version_id: Some(dep_file.version_id),
                    version_number: dep_file.version_number.clone(),
                    filename: dep_file.filename.clone(),
                    sha512: Some(dep_sha),
                    sha256: None,
                    auto_update: true,
                    installed_at: Utc::now().to_rfc3339(),
                });
                deps_installed.push(dep_file.filename);
            }
        }
    }

    storage::save_instance_lockfile(config, &instance.id, &lock)?;

    Ok(InstallStoreModResponse {
        mod_name: mod_name.to_string(),
        filename: resolved.filename,
        version_number: resolved.version_number,
        source: "modrinth".to_string(),
        dependencies_installed: deps_installed,
    })
}
