use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

use base64::{engine::general_purpose::STANDARD as B64_STANDARD, Engine as _};
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha1::{Digest, Sha1};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::Semaphore;

use crate::automod;
use crate::models::{
    AppConfig, Instance, LaunchProgressEvent, McVersionItem, MicrosoftAccount, ModLoader,
    SkinTextureResult,
};
use crate::storage;

const USER_AGENT: &str = "VoidCraftLauncher/1.0.0";

#[derive(Debug, Deserialize)]
struct MojangVersionManifest {
    versions: Vec<MojangManifestEntry>,
}

#[derive(Debug, Deserialize)]
struct MojangManifestEntry {
    id: String,
    #[serde(rename = "type")]
    version_type: String,
    #[serde(rename = "releaseTime")]
    release_time: String,
    url: String,
}

#[derive(Debug, Deserialize)]
struct FabricLoaderEntry {
    loader: FabricLoaderMeta,
}

#[derive(Debug, Deserialize)]
struct FabricLoaderMeta {
    version: String,
    #[serde(default)]
    stable: bool,
}

#[derive(Debug, Deserialize)]
struct QuiltLoaderEntry {
    loader: QuiltLoaderMeta,
}

#[derive(Debug, Deserialize)]
struct QuiltLoaderMeta {
    version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoaderVersionItem {
    pub version: String,
    pub stable: bool,
}

fn http_client() -> Result<Client, String> {
    Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| format!("Falha ao inicializar cliente HTTP: {e}"))
}

fn emit_progress(app: &AppHandle, stage: &str, message: &str, progress: f32, detail: Option<String>) {
    let _ = app.emit(
        "launch-progress",
        LaunchProgressEvent {
            stage: stage.to_string(),
            message: message.to_string(),
            progress,
            detail,
        },
    );
}

fn emit_log(app: &AppHandle, line: &str) {
    let _ = app.emit("game-log", line.to_string());
}

pub async fn fetch_mc_versions() -> Result<Vec<McVersionItem>, String> {
    let client = http_client()?;
    let resp = client
        .get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
        .send()
        .await
        .map_err(|e| format!("Erro ao buscar versões da Mojang: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Mojang retornou status {}", resp.status()));
    }

    let manifest: MojangVersionManifest = resp
        .json()
        .await
        .map_err(|e| format!("JSON de versões Mojang inválido: {e}"))?;

    Ok(manifest
        .versions
        .into_iter()
        .map(|v| McVersionItem {
            id: v.id,
            version_type: v.version_type,
            release_time: v.release_time,
            url: v.url,
        })
        .collect())
}

pub async fn fetch_loader_versions(
    loader: &ModLoader,
    mc_version: &str,
) -> Result<Vec<LoaderVersionItem>, String> {
    let client = http_client()?;
    match loader {
        ModLoader::Vanilla => Ok(vec![]),
        ModLoader::Fabric => {
            let url = format!(
                "https://meta.fabricmc.net/v2/versions/loader/{}",
                urlencoding::encode(mc_version)
            );
            let resp = client
                .get(&url)
                .send()
                .await
                .map_err(|e| format!("Erro ao buscar Fabric Loader: {e}"))?;
            if !resp.status().is_success() {
                return Ok(vec![]);
            }
            let entries: Vec<FabricLoaderEntry> = resp.json().await.unwrap_or_default();
            Ok(entries
                .into_iter()
                .map(|e| LoaderVersionItem {
                    version: e.loader.version,
                    stable: e.loader.stable,
                })
                .collect())
        }
        ModLoader::Quilt => {
            let url = format!(
                "https://meta.quiltmc.org/v3/versions/loader/{}",
                urlencoding::encode(mc_version)
            );
            let resp = client
                .get(&url)
                .send()
                .await
                .map_err(|e| format!("Erro ao buscar Quilt Loader: {e}"))?;
            if !resp.status().is_success() {
                return Ok(vec![]);
            }
            let entries: Vec<QuiltLoaderEntry> = resp.json().await.unwrap_or_default();
            Ok(entries
                .into_iter()
                .map(|e| LoaderVersionItem {
                    version: e.loader.version,
                    stable: true,
                })
                .collect())
        }
        ModLoader::NeoForge => Ok(vec![]),
    }
}

fn sha1_matches(path: &Path, expected_sha1: &str) -> bool {
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    let mut hasher = Sha1::new();
    hasher.update(&bytes);
    let actual = hex::encode(hasher.finalize());
    actual.eq_ignore_ascii_case(expected_sha1)
}

async fn download_to_path(
    client: &Client,
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
) -> Result<(), String> {
    if dest.exists() {
        if let Some(sha1) = expected_sha1 {
            if sha1_matches(dest, sha1) {
                return Ok(());
            }
        } else {
            return Ok(());
        }
    }

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Erro ao criar diretório '{}': {e}", parent.display()))?;
    }

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Erro ao baixar '{url}': {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Falha HTTP {} ao baixar {url}", resp.status()));
    }

    let tmp = dest.with_extension("part");
    let mut file = tokio::fs::File::create(&tmp)
        .await
        .map_err(|e| format!("Erro ao criar arquivo '{}': {e}", tmp.display()))?;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Erro durante download de '{url}': {e}"))?;
        file.write_all(&bytes)
            .await
            .map_err(|e| format!("Erro ao gravar '{}': {e}", tmp.display()))?;
    }
    file.flush()
        .await
        .map_err(|e| format!("Erro ao finalizar '{}': {e}", tmp.display()))?;
    drop(file);

    if let Some(sha1) = expected_sha1 {
        if !sha1_matches(&tmp, sha1) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("SHA-1 inválido para '{url}'"));
        }
    }

    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&tmp, dest).map_err(|e| format!("Erro ao salvar '{}': {e}", dest.display()))?;
    Ok(())
}

fn find_java_exe_in_dir(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join("bin").join("java.exe");
    if direct.exists() {
        return Some(direct);
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let candidate = p.join("bin").join("java.exe");
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

pub async fn ensure_java_runtime(
    major_version: u32,
    config: &AppConfig,
    app: &AppHandle,
) -> Result<PathBuf, String> {
    if let Some(custom) = &config.custom_java_path {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.exists() {
                return Ok(p);
            }
        }
    }

    let runtime_dir = Path::new(&config.data_dir)
        .join("runtimes")
        .join(format!("java-{major_version}"));
    if let Some(found) = find_java_exe_in_dir(&runtime_dir) {
        return Ok(found);
    }

    fs::create_dir_all(&runtime_dir)
        .map_err(|e| format!("Erro ao criar pasta Java runtime: {e}"))?;
    emit_progress(
        app,
        "java",
        &format!("Baixando Java {major_version} (Eclipse Temurin) automaticamente..."),
        30.0,
        None,
    );

    let url = format!(
        "https://api.adoptium.net/v3/binary/latest/{major_version}/ga/windows/x64/jre/hotspot/normal/eclipse"
    );
    let zip_path = runtime_dir.join("temurin-jre.zip");
    let client = http_client()?;
    download_to_path(&client, &url, &zip_path, None).await?;

    emit_progress(
        app,
        "java",
        &format!("Extraindo Java {major_version}..."),
        38.0,
        None,
    );

    let zip_path_clone = zip_path.clone();
    let runtime_dir_clone = runtime_dir.clone();
    tokio::task::spawn_blocking(move || -> Result<(), String> {
        let file = fs::File::open(&zip_path_clone)
            .map_err(|e| format!("Erro ao abrir zip do Java: {e}"))?;
        let mut archive =
            zip::ZipArchive::new(file).map_err(|e| format!("Zip do Java inválido: {e}"))?;
        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| format!("Erro ao ler entrada zip Java: {e}"))?;
            let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
                continue;
            };
            let out_path = runtime_dir_clone.join(enclosed);
            if entry.is_dir() {
                fs::create_dir_all(&out_path)
                    .map_err(|e| format!("Erro ao criar pasta Java: {e}"))?;
            } else {
                if let Some(p) = out_path.parent() {
                    fs::create_dir_all(p)
                        .map_err(|e| format!("Erro ao criar subpasta Java: {e}"))?;
                }
                let mut outfile = fs::File::create(&out_path)
                    .map_err(|e| format!("Erro ao criar arquivo Java: {e}"))?;
                std::io::copy(&mut entry, &mut outfile)
                    .map_err(|e| format!("Erro ao extrair Java: {e}"))?;
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("Erro na thread de extração Java: {e}"))??;

    let _ = fs::remove_file(&zip_path);
    find_java_exe_in_dir(&runtime_dir)
        .ok_or_else(|| format!("java.exe não encontrado após extrair Java {major_version}"))
}

fn rules_allow_windows(rules: Option<&Vec<Value>>) -> bool {
    let Some(rules_list) = rules else {
        return true;
    };
    if rules_list.is_empty() {
        return true;
    }

    let mut allowed = false;
    for rule in rules_list {
        let action = rule
            .get("action")
            .and_then(|v| v.as_str())
            .unwrap_or("allow");

        if rule.get("features").is_some() {
            continue;
        }

        let os_matches = match rule.get("os") {
            Some(os_obj) => {
                let name_ok = os_obj
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(|n| n == "windows")
                    .unwrap_or(true);
                let arch_ok = os_obj
                    .get("arch")
                    .and_then(|v| v.as_str())
                    .map(|a| a == "x86_64" || a == "amd64")
                    .unwrap_or(true);
                name_ok && arch_ok
            }
            None => true,
        };

        if os_matches {
            allowed = action == "allow";
        }
    }
    allowed
}

fn maven_coords_to_path_and_url(name: &str, base_url: Option<&str>) -> Option<(String, String)> {
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() < 3 {
        return None;
    }
    let group_path = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let classifier = parts.get(3).copied();

    let filename = if let Some(cls) = classifier {
        format!("{artifact}-{version}-{cls}.jar")
    } else {
        format!("{artifact}-{version}.jar")
    };

    let rel_path = format!("{group_path}/{artifact}/{version}/{filename}");
    let repo = base_url
        .unwrap_or("https://libraries.minecraft.net/")
        .trim_end_matches('/');
    let url = format!("{repo}/{rel_path}");
    Some((rel_path, url))
}

fn default_java_major(mc_version: &str) -> u32 {
    let parts: Vec<u32> = mc_version
        .split('.')
        .filter_map(|p| p.parse::<u32>().ok())
        .collect();
    let minor = parts.get(1).copied().unwrap_or(21);
    let patch = parts.get(2).copied().unwrap_or(0);
    if minor > 20 || (minor == 20 && patch >= 5) {
        21
    } else if minor >= 18 {
        17
    } else if minor == 17 {
        16
    } else {
        8
    }
}

pub async fn prepare_and_launch_instance(
    instance: &Instance,
    account: &MicrosoftAccount,
    config: &AppConfig,
    app: AppHandle,
) -> Result<(), String> {
    // 1. Pre-launch Auto-Update Modrinth & AI Hub sync
    emit_progress(
        &app,
        "sync",
        "Sincronizando Auto-Mod e AI Hub antes de iniciar...",
        4.0,
        None,
    );
    let sync_res = automod::prelaunch_sync_and_update_mods(instance, config, Some(&app)).await?;
    for u in &sync_res.updated {
        emit_log(&app, &format!("[Auto-Update] Atualizado: {u}"));
    }
    for i in &sync_res.installed {
        emit_log(&app, &format!("[Auto-Mod] Instalado: {i}"));
    }
    for e in &sync_res.errors {
        emit_log(&app, &format!("[Aviso Mods] {e}"));
    }

    let client = http_client()?;
    emit_progress(
        &app,
        "metadata",
        &format!("Obtendo metadados do Minecraft {}...", instance.mc_version),
        25.0,
        None,
    );

    // 2. Mojang Version JSON
    let version_dir = Path::new(&config.data_dir)
        .join("versions")
        .join(&instance.mc_version);
    fs::create_dir_all(&version_dir)
        .map_err(|e| format!("Erro ao criar pasta da versão: {e}"))?;
    let vanilla_json_path = version_dir.join(format!("{}.json", instance.mc_version));

    let vanilla_json: Value = if vanilla_json_path.exists() {
        let raw = fs::read_to_string(&vanilla_json_path)
            .map_err(|e| format!("Erro ao ler JSON da versão: {e}"))?;
        serde_json::from_str(&raw).map_err(|e| format!("JSON da versão inválido: {e}"))?
    } else {
        let versions = fetch_mc_versions().await?;
        let entry = versions
            .into_iter()
            .find(|v| v.id == instance.mc_version)
            .ok_or_else(|| format!("Versão '{}' não encontrada na Mojang.", instance.mc_version))?;
        let text = client
            .get(&entry.url)
            .send()
            .await
            .map_err(|e| format!("Erro ao baixar manifesto da versão: {e}"))?
            .text()
            .await
            .map_err(|e| format!("Erro ao ler manifesto da versão: {e}"))?;
        fs::write(&vanilla_json_path, &text)
            .map_err(|e| format!("Erro ao salvar manifesto da versão: {e}"))?;
        serde_json::from_str(&text).map_err(|e| format!("Manifesto da versão inválido: {e}"))?
    };

    // 3. Modloader Profile JSON (Fabric / Quilt)
    let mut loader_json: Option<Value> = None;
    if instance.loader == ModLoader::Fabric || instance.loader == ModLoader::Quilt {
        let loader_ver = match &instance.loader_version {
            Some(v) if !v.trim().is_empty() => v.clone(),
            _ => {
                let list = fetch_loader_versions(&instance.loader, &instance.mc_version).await?;
                list.iter()
                    .find(|l| l.stable)
                    .or_else(|| list.first())
                    .map(|l| l.version.clone())
                    .ok_or_else(|| {
                        format!(
                            "Nenhuma versão do {} disponível para Minecraft {}.",
                            instance.loader.display_name(),
                            instance.mc_version
                        )
                    })?
            }
        };

        let profile_url = match instance.loader {
            ModLoader::Fabric => format!(
                "https://meta.fabricmc.net/v2/versions/loader/{}/{}/profile/json",
                urlencoding::encode(&instance.mc_version),
                urlencoding::encode(&loader_ver)
            ),
            ModLoader::Quilt => format!(
                "https://meta.quiltmc.org/v3/versions/loader/{}/{}/profile/json",
                urlencoding::encode(&instance.mc_version),
                urlencoding::encode(&loader_ver)
            ),
            _ => String::new(),
        };

        let cache_name = format!(
            "{}-{}-{}.json",
            instance.loader.as_str(),
            instance.mc_version,
            loader_ver
        );
        let cache_path = version_dir.join(cache_name);
        let text = if cache_path.exists() {
            fs::read_to_string(&cache_path)
                .map_err(|e| format!("Erro ao ler JSON do modloader: {e}"))?
        } else {
            let t = client
                .get(&profile_url)
                .send()
                .await
                .map_err(|e| format!("Erro ao baixar perfil do modloader: {e}"))?
                .text()
                .await
                .map_err(|e| format!("Erro ao ler perfil do modloader: {e}"))?;
            let _ = fs::write(&cache_path, &t);
            t
        };

        loader_json = Some(
            serde_json::from_str(&text)
                .map_err(|e| format!("JSON do modloader inválido: {e}"))?,
        );
    }

    // 4. Ensure Java Runtime
    let java_major = vanilla_json
        .get("javaVersion")
        .and_then(|j| j.get("majorVersion"))
        .and_then(|m| m.as_u64())
        .map(|v| v as u32)
        .unwrap_or_else(|| default_java_major(&instance.mc_version));

    let java_exe = ensure_java_runtime(java_major, config, &app).await?;

    // 5. Client JAR
    emit_progress(
        &app,
        "client",
        &format!("Verificando client {}.jar...", instance.mc_version),
        42.0,
        None,
    );
    let client_dl = vanilla_json
        .get("downloads")
        .and_then(|d| d.get("client"))
        .ok_or_else(|| "Manifesto Mojang sem download do client.jar".to_string())?;
    let client_url = client_dl
        .get("url")
        .and_then(|u| u.as_str())
        .ok_or_else(|| "URL do client.jar ausente".to_string())?;
    let client_sha1 = client_dl.get("sha1").and_then(|s| s.as_str());
    let client_jar_path = version_dir.join(format!("{}.jar", instance.mc_version));
    download_to_path(&client, client_url, &client_jar_path, client_sha1).await?;

    // 6. Libraries & Natives
    emit_progress(
        &app,
        "libraries",
        "Baixando bibliotecas e nativos...",
        50.0,
        None,
    );
    let libs_dir = Path::new(&config.data_dir).join("libraries");
    let natives_dir = storage::instance_dir(config, &instance.id).join("natives");
    fs::create_dir_all(&natives_dir)
        .map_err(|e| format!("Erro ao criar pasta natives: {e}"))?;

    let mut classpath_entries: Vec<PathBuf> = Vec::new();
    let mut seen_coords: HashSet<String> = HashSet::new();
    let mut lib_downloads: Vec<(String, PathBuf, Option<String>, bool)> = Vec::new();

    let mut all_libs: Vec<Value> = Vec::new();
    if let Some(ljson) = &loader_json {
        if let Some(arr) = ljson.get("libraries").and_then(|v| v.as_array()) {
            all_libs.extend(arr.clone());
        }
    }
    if let Some(arr) = vanilla_json.get("libraries").and_then(|v| v.as_array()) {
        all_libs.extend(arr.clone());
    }

    for lib in &all_libs {
        let rules = lib.get("rules").and_then(|v| v.as_array());
        if !rules_allow_windows(rules) {
            continue;
        }

        let name = lib.get("name").and_then(|v| v.as_str()).unwrap_or("");
        // Deduplicate by group:artifact
        let coord_key = name
            .split(':')
            .take(2)
            .collect::<Vec<_>>()
            .join(":");

        if let Some(downloads) = lib.get("downloads") {
            if let Some(artifact) = downloads.get("artifact") {
                if let (Some(path_rel), Some(url)) = (
                    artifact.get("path").and_then(|v| v.as_str()),
                    artifact.get("url").and_then(|v| v.as_str()),
                ) {
                    if !coord_key.is_empty() && !seen_coords.insert(format!("{coord_key}:main")) {
                        // Already added by loader override
                    } else {
                        let dest = libs_dir.join(path_rel.replace('/', "\\"));
                        let sha1 = artifact
                            .get("sha1")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        classpath_entries.push(dest.clone());
                        lib_downloads.push((url.to_string(), dest, sha1, false));
                    }
                }
            }

            if let Some(classifiers) = downloads.get("classifiers") {
                let native_key = lib
                    .get("natives")
                    .and_then(|n| n.get("windows"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.replace("${arch}", "64"));
                if let Some(nk) = native_key {
                    if let Some(native_art) = classifiers.get(&nk) {
                        if let (Some(path_rel), Some(url)) = (
                            native_art.get("path").and_then(|v| v.as_str()),
                            native_art.get("url").and_then(|v| v.as_str()),
                        ) {
                            let dest = libs_dir.join(path_rel.replace('/', "\\"));
                            let sha1 = native_art
                                .get("sha1")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string());
                            lib_downloads.push((url.to_string(), dest, sha1, true));
                        }
                    }
                }
            }
        } else if !name.is_empty() {
            let base_url = lib.get("url").and_then(|v| v.as_str());
            if let Some((path_rel, url)) = maven_coords_to_path_and_url(name, base_url) {
                if seen_coords.insert(format!("{coord_key}:main")) {
                    let dest = libs_dir.join(path_rel.replace('/', "\\"));
                    let sha1 = lib
                        .get("sha1")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    classpath_entries.push(dest.clone());
                    lib_downloads.push((url, dest, sha1, false));
                }
            }
        }
    }

    let sem = Arc::new(Semaphore::new(12));
    let mut handles = Vec::new();
    for (url, dest, sha1, is_native) in lib_downloads {
        let permit = sem.clone();
        let client_c = client.clone();
        let natives_c = natives_dir.clone();
        handles.push(tokio::spawn(async move {
            let _guard = permit.acquire().await.map_err(|e| e.to_string())?;
            download_to_path(&client_c, &url, &dest, sha1.as_deref()).await?;
            if is_native {
                tokio::task::spawn_blocking(move || -> Result<(), String> {
                    let file = fs::File::open(&dest)
                        .map_err(|e| format!("Erro ao abrir native jar: {e}"))?;
                    let mut zip = zip::ZipArchive::new(file)
                        .map_err(|e| format!("Native jar inválido: {e}"))?;
                    for i in 0..zip.len() {
                        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
                        let Some(name) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
                            continue;
                        };
                        let s = name.to_string_lossy();
                        if entry.is_dir() || s.starts_with("META-INF") {
                            continue;
                        }
                        if s.ends_with(".dll") {
                            if let Some(fname) = name.file_name() {
                                let out = natives_c.join(fname);
                                let mut f = fs::File::create(out).map_err(|e| e.to_string())?;
                                let mut buf = Vec::new();
                                entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
                                std::io::Write::write_all(&mut f, &buf).map_err(|e| e.to_string())?;
                            }
                        }
                    }
                    Ok(())
                })
                .await
                .map_err(|e| e.to_string())??;
            }
            Ok::<(), String>(())
        }));
    }

    for h in handles {
        h.await.map_err(|e| format!("Erro na task de biblioteca: {e}"))??;
    }

    classpath_entries.push(client_jar_path.clone());

    // 7. Assets
    emit_progress(
        &app,
        "assets",
        "Verificando assets (sons, texturas, idiomas)...",
        70.0,
        None,
    );
    let asset_index_obj = vanilla_json
        .get("assetIndex")
        .ok_or_else(|| "assetIndex ausente no manifesto Mojang".to_string())?;
    let asset_index_id = asset_index_obj
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "ID do assetIndex ausente".to_string())?;
    let asset_index_url = asset_index_obj
        .get("url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "URL do assetIndex ausente".to_string())?;
    let asset_index_sha1 = asset_index_obj.get("sha1").and_then(|v| v.as_str());

    let assets_dir = Path::new(&config.data_dir).join("assets");
    let index_path = assets_dir
        .join("indexes")
        .join(format!("{asset_index_id}.json"));
    download_to_path(&client, asset_index_url, &index_path, asset_index_sha1).await?;

    let index_raw = fs::read_to_string(&index_path)
        .map_err(|e| format!("Erro ao ler asset index: {e}"))?;
    let index_json: Value =
        serde_json::from_str(&index_raw).map_err(|e| format!("Asset index inválido: {e}"))?;

    if let Some(objects) = index_json.get("objects").and_then(|v| v.as_object()) {
        let mut missing_assets = Vec::new();
        for (_name, obj) in objects {
            if let Some(hash) = obj.get("hash").and_then(|v| v.as_str()) {
                if hash.len() >= 2 {
                    let prefix = &hash[..2];
                    let dest = assets_dir.join("objects").join(prefix).join(hash);
                    if !dest.exists() {
                        let url = format!("https://resources.download.minecraft.net/{prefix}/{hash}");
                        missing_assets.push((url, dest, hash.to_string()));
                    }
                }
            }
        }

        let total_missing = missing_assets.len();
        if total_missing > 0 {
            emit_progress(
                &app,
                "assets",
                &format!("Baixando {total_missing} arquivos de assets..."),
                78.0,
                None,
            );
            let sem_assets = Arc::new(Semaphore::new(16));
            let mut asset_handles = Vec::new();
            for (url, dest, hash) in missing_assets {
                let permit = sem_assets.clone();
                let client_c = client.clone();
                asset_handles.push(tokio::spawn(async move {
                    let _guard = permit.acquire().await.map_err(|e| e.to_string())?;
                    download_to_path(&client_c, &url, &dest, Some(&hash)).await
                }));
            }
            for h in asset_handles {
                h.await.map_err(|e| format!("Erro de download de asset: {e}"))??;
            }
        }
    }

    // 8. Build JVM + Game Arguments and Launch
    emit_progress(&app, "launch", "Iniciando Minecraft...", 94.0, None);

    let main_class = loader_json
        .as_ref()
        .and_then(|l| l.get("mainClass"))
        .and_then(|v| v.as_str())
        .or_else(|| vanilla_json.get("mainClass").and_then(|v| v.as_str()))
        .ok_or_else(|| "mainClass ausente no manifesto".to_string())?
        .to_string();

    let classpath = classpath_entries
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(";");

    let game_dir = storage::instance_dir(config, &instance.id);
    let ram = instance.ram_mb.unwrap_or(config.ram_mb).max(1024);

    let mut args: Vec<String> = Vec::new();
    args.push(format!("-Xmx{ram}M"));
    args.push("-Xms512M".to_string());
    for extra in config.jvm_args.split_whitespace() {
        args.push(extra.to_string());
    }
    args.push(format!("-Djava.library.path={}", natives_dir.display()));
    args.push("-Dminecraft.launcher.brand=VoidCraft".to_string());
    args.push("-Dminecraft.launcher.version=1.0.0".to_string());

    if let Some(ljson) = &loader_json {
        if let Some(jvm_arr) = ljson
            .get("arguments")
            .and_then(|a| a.get("jvm"))
            .and_then(|v| v.as_array())
        {
            for item in jvm_arr {
                if let Some(s) = item.as_str() {
                    args.push(
                        s.replace("${natives_directory}", &natives_dir.to_string_lossy())
                            .replace("${launcher_name}", "VoidCraft")
                            .replace("${launcher_version}", "1.0.0")
                            .replace("${classpath}", &classpath),
                    );
                }
            }
        }
    }

    args.push("-cp".to_string());
    args.push(classpath);
    args.push(main_class);

    args.extend([
        "--username".to_string(),
        account.username.clone(),
        "--version".to_string(),
        instance.mc_version.clone(),
        "--gameDir".to_string(),
        game_dir.to_string_lossy().to_string(),
        "--assetsDir".to_string(),
        assets_dir.to_string_lossy().to_string(),
        "--assetIndex".to_string(),
        asset_index_id.to_string(),
        "--uuid".to_string(),
        account.uuid.clone(),
        "--accessToken".to_string(),
        account.access_token.clone(),
        "--userType".to_string(),
        "msa".to_string(),
        "--xuid".to_string(),
        account.xuid.clone(),
        "--versionType".to_string(),
        "VoidCraft".to_string(),
    ]);

    if let Some(ljson) = &loader_json {
        if let Some(game_arr) = ljson
            .get("arguments")
            .and_then(|a| a.get("game"))
            .and_then(|v| v.as_array())
        {
            for item in game_arr {
                if let Some(s) = item.as_str() {
                    if !s.starts_with("${") {
                        args.push(s.to_string());
                    }
                }
            }
        }
    }

    let mut cmd = Command::new(&java_exe);
    cmd.args(&args)
        .current_dir(&game_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Falha ao iniciar processo Java ({}): {e}", java_exe.display()))?;

    emit_progress(
        &app,
        "running",
        &format!("Minecraft {} em execução!", instance.mc_version),
        100.0,
        None,
    );

    if let Some(stdout) = child.stdout.take() {
        let app_out = app.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                emit_log(&app_out, &line);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let app_err = app.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                emit_log(&app_err, &format!("[ERR] {line}"));
            }
        });
    }

    tokio::spawn(async move {
        let status = child.wait().await;
        let code = status.ok().and_then(|s| s.code()).unwrap_or(-1);
        let _ = app.emit("game-exited", code);
    });

    Ok(())
}

pub fn parse_mojang_textures_b64(b64: &str) -> Result<(String, bool), String> {
    let decoded = B64_STANDARD
        .decode(b64.trim())
        .map_err(|e| format!("Base64 de textura Mojang inválido: {e}"))?;
    let val: Value = serde_json::from_slice(&decoded)
        .map_err(|e| format!("JSON de textura Mojang inválido: {e}"))?;

    let skin_obj = val
        .get("textures")
        .and_then(|t| t.get("SKIN"))
        .ok_or_else(|| "Perfil não possui skin personalizada.".to_string())?;

    let url = skin_obj
        .get("url")
        .and_then(|u| u.as_str())
        .ok_or_else(|| "URL da skin ausente.".to_string())?
        .to_string();

    let slim = skin_obj
        .get("metadata")
        .and_then(|m| m.get("model"))
        .and_then(|m| m.as_str())
        .map(|s| s.eq_ignore_ascii_case("slim"))
        .unwrap_or(false);

    Ok((url, slim))
}

pub async fn fetch_minecraft_skin_texture(
    username_or_uuid: Option<&str>,
    direct_skin_url: Option<&str>,
) -> Result<SkinTextureResult, String> {
    let client = http_client()?;

    if let Some(direct) = direct_skin_url.map(str::trim).filter(|s| !s.is_empty()) {
        let bytes = client
            .get(direct)
            .send()
            .await
            .map_err(|e| format!("Erro ao baixar skin da conta: {e}"))?
            .bytes()
            .await
            .map_err(|e| format!("Erro ao ler bytes da skin: {e}"))?;
        let data_url = format!("data:image/png;base64,{}", B64_STANDARD.encode(&bytes));
        return Ok(SkinTextureResult {
            data_url,
            slim: false,
            username: username_or_uuid.map(|s| s.to_string()),
            uuid: None,
        });
    }

    let query = username_or_uuid
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Informe um nick ou UUID do Minecraft.".to_string())?;

    let clean_hex = query.replace('-', "");
    let is_uuid = clean_hex.len() == 32 && clean_hex.chars().all(|c| c.is_ascii_hexdigit());

    let (resolved_uuid, resolved_name) = if is_uuid {
        (clean_hex, None)
    } else {
        let lookup_url = format!(
            "https://api.mojang.com/users/profiles/minecraft/{}",
            urlencoding::encode(query)
        );
        let resp = client
            .get(&lookup_url)
            .send()
            .await
            .map_err(|e| format!("Erro ao consultar nick na Mojang: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Jogador '{query}' não encontrado na Mojang."));
        }
        let data: Value = resp
            .json()
            .await
            .map_err(|e| format!("Resposta inválida da Mojang: {e}"))?;
        let id = data
            .get("id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "UUID não retornado pela Mojang.".to_string())?
            .to_string();
        let name = data
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        (id, name)
    };

    let sess_url = format!(
        "https://sessionserver.mojang.com/session/minecraft/profile/{resolved_uuid}"
    );
    let sess_resp = client
        .get(&sess_url)
        .send()
        .await
        .map_err(|e| format!("Erro ao consultar skin na Mojang: {e}"))?;
    if !sess_resp.status().is_success() {
        return Err(format!(
            "Não foi possível carregar o perfil de skin ({}).",
            sess_resp.status()
        ));
    }

    let sess_val: Value = sess_resp
        .json()
        .await
        .map_err(|e| format!("JSON de sessão Mojang inválido: {e}"))?;

    let final_name = resolved_name.or_else(|| {
        sess_val
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    });

    let tex_b64 = sess_val
        .get("properties")
        .and_then(|p| p.as_array())
        .and_then(|arr| {
            arr.iter()
                .find(|prop| prop.get("name").and_then(|n| n.as_str()) == Some("textures"))
        })
        .and_then(|prop| prop.get("value"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Propriedade de textura ausente no perfil.".to_string())?;

    let (skin_url, slim) = parse_mojang_textures_b64(tex_b64)?;
    let png_bytes = client
        .get(&skin_url)
        .send()
        .await
        .map_err(|e| format!("Erro ao baixar textura oficial da skin: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Erro ao ler PNG da skin: {e}"))?;

    let data_url = format!("data:image/png;base64,{}", B64_STANDARD.encode(&png_bytes));
    Ok(SkinTextureResult {
        data_url,
        slim,
        username: final_name,
        uuid: Some(resolved_uuid),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mojang_skin_textures_base64_and_slim_model() {
        let json = r#"{
            "textures": {
                "SKIN": {
                    "url": "https://textures.minecraft.net/texture/abc123",
                    "metadata": { "model": "slim" }
                }
            }
        }"#;
        let b64 = B64_STANDARD.encode(json.as_bytes());
        let (url, slim) = parse_mojang_textures_b64(&b64).unwrap();
        assert_eq!(url, "https://textures.minecraft.net/texture/abc123");
        assert!(slim);
    }
}
