use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use futures_util::StreamExt;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

use crate::models::{
    AiManifest, AppConfig, CustomModRule, CustomModSource, InstalledModRecord, Instance,
    InstanceLockfile, InstanceModFileView, LaunchProgressEvent, ModLoader, ModSyncResult,
};
use crate::modrinth;
use crate::storage;

#[derive(Debug, Deserialize)]
struct GithubReleaseApi {
    tag_name: String,
    #[serde(default)]
    assets: Vec<GithubAssetApi>,
}

#[derive(Debug, Deserialize)]
struct GithubAssetApi {
    name: String,
    browser_download_url: String,
}

fn emit_progress(app: Option<&AppHandle>, stage: &str, message: &str, progress: f32, detail: Option<String>) {
    if let Some(handle) = app {
        let _ = handle.emit(
            "launch-progress",
            LaunchProgressEvent {
                stage: stage.to_string(),
                message: message.to_string(),
                progress,
                detail,
            },
        );
    }
}

pub fn compute_file_sha256(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("Erro ao ler '{}': {e}", path.display()))?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok(hex::encode(hasher.finalize()))
}

pub fn resolve_local_custom_path(ai_hub_dir: &str, raw_path: &str) -> PathBuf {
    let p = PathBuf::from(raw_path);
    if p.is_absolute() {
        p
    } else {
        Path::new(ai_hub_dir).join(p)
    }
}

pub fn custom_mod_matches_instance(rule: &CustomModRule, instance: &Instance) -> bool {
    let version_ok = rule.game_versions.is_empty()
        || rule
            .game_versions
            .iter()
            .any(|v| v == "*" || v.eq_ignore_ascii_case(&instance.mc_version));

    let loader_str = instance.loader.as_str();
    let loader_ok = rule.loaders.is_empty()
        || rule
            .loaders
            .iter()
            .any(|l| l == "*" || l.eq_ignore_ascii_case(loader_str));

    let instance_ok = rule.target_instances.is_empty()
        || rule.target_instances.iter().any(|t| {
            t == "*"
                || t.eq_ignore_ascii_case(&instance.id)
                || t.eq_ignore_ascii_case(&instance.name)
        });

    version_ok && loader_ok && instance_ok
}

pub async fn load_effective_manifest(config: &AppConfig) -> Result<AiManifest, String> {
    let mut local = storage::load_local_manifest(config)?;

    let remote_url = config
        .remote_manifest_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            local
                .remote_manifest_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .map(|s| s.to_string());

    if let Some(url) = remote_url {
        let client = modrinth::client()?;
        if let Ok(resp) = client.get(&url).send().await {
            if resp.status().is_success() {
                if let Ok(remote) = resp.json::<AiManifest>().await {
                    // Merge remote rules without overwriting local explicit rules with same slug/id
                    for r_mod in remote.modrinth_mods {
                        if !local
                            .modrinth_mods
                            .iter()
                            .any(|m| m.slug.eq_ignore_ascii_case(&r_mod.slug))
                        {
                            local.modrinth_mods.push(r_mod);
                        }
                    }
                    for r_custom in remote.custom_mods {
                        if !local
                            .custom_mods
                            .iter()
                            .any(|c| c.id.eq_ignore_ascii_case(&r_custom.id))
                        {
                            local.custom_mods.push(r_custom);
                        }
                    }
                }
            }
        }
    }

    Ok(local)
}

async fn download_custom_url(url: &str, dest: &Path) -> Result<String, String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Erro ao criar pasta destino: {e}"))?;
    }
    let client = modrinth::client()?;
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Erro ao baixar mod customizado '{url}': {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Download customizado falhou ({}): {url}", resp.status()));
    }

    let tmp = dest.with_extension("jar.part");
    let mut file = tokio::fs::File::create(&tmp)
        .await
        .map_err(|e| format!("Erro ao criar arquivo temporário: {e}"))?;
    let mut hasher = Sha256::new();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Erro ao ler stream: {e}"))?;
        hasher.update(&bytes);
        file.write_all(&bytes)
            .await
            .map_err(|e| format!("Erro ao gravar mod: {e}"))?;
    }
    file.flush()
        .await
        .map_err(|e| format!("Erro ao finalizar arquivo: {e}"))?;
    drop(file);

    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&tmp, dest).map_err(|e| format!("Erro ao mover mod customizado: {e}"))?;
    Ok(hex::encode(hasher.finalize()))
}

async fn resolve_github_asset(
    repo: &str,
    asset_pattern: Option<&str>,
) -> Result<(String, String, String), String> {
    let client = modrinth::client()?;
    let url = format!("https://api.github.com/repos/{}/releases/latest", repo.trim());
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Erro ao consultar GitHub Release '{repo}': {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API retornou {} para '{repo}'", resp.status()));
    }

    let release: GithubReleaseApi = resp
        .json()
        .await
        .map_err(|e| format!("JSON inválido do GitHub Release: {e}"))?;

    let pattern = asset_pattern.unwrap_or(".jar");
    let asset = release
        .assets
        .iter()
        .find(|a| a.name.contains(pattern) && a.name.ends_with(".jar"))
        .or_else(|| release.assets.iter().find(|a| a.name.ends_with(".jar")))
        .ok_or_else(|| format!("Nenhum arquivo .jar encontrado na release mais recente de '{repo}'"))?;

    Ok((
        release.tag_name,
        asset.name.clone(),
        asset.browser_download_url.clone(),
    ))
}

async fn install_or_update_custom_rule(
    rule: &CustomModRule,
    mods_dir: &Path,
    config: &AppConfig,
    existing_idx: Option<usize>,
    lock: &mut InstanceLockfile,
) -> Result<bool, String> {
    fs::create_dir_all(mods_dir).map_err(|e| format!("Erro ao criar pasta mods: {e}"))?;

    match rule.source_type {
        CustomModSource::LocalFile => {
            let raw_local = rule
                .local_path
                .as_deref()
                .ok_or_else(|| format!("Custom mod '{}' sem local_path definido", rule.name))?;
            let src_path = resolve_local_custom_path(&config.ai_hub_dir, raw_local);
            if !src_path.exists() {
                return Err(format!(
                    "Arquivo local não encontrado para '{}': {}",
                    rule.name,
                    src_path.display()
                ));
            }

            let src_sha256 = compute_file_sha256(&src_path)?;
            let src_filename = src_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("custom-mod.jar")
                .to_string();

            if let Some(idx) = existing_idx {
                let rec = &lock.mods[idx];
                let existing_file = mods_dir.join(&rec.filename);
                if rec.sha256.as_deref() == Some(&src_sha256)
                    && rec.version_number == rule.version
                    && existing_file.exists()
                {
                    return Ok(false);
                }
                if existing_file.exists() {
                    let _ = fs::remove_file(existing_file);
                }
            }

            let dest_path = mods_dir.join(&src_filename);
            fs::copy(&src_path, &dest_path)
                .map_err(|e| format!("Erro ao copiar mod '{}': {e}", rule.name))?;

            let record = InstalledModRecord {
                id: format!("custom:{}", rule.id),
                name: rule.name.clone(),
                source: "custom".to_string(),
                slug_or_custom_id: rule.id.clone(),
                project_id: None,
                version_id: Some(src_sha256.clone()),
                version_number: rule.version.clone(),
                filename: src_filename,
                sha512: None,
                sha256: Some(src_sha256),
                auto_update: rule.auto_update,
                installed_at: Utc::now().to_rfc3339(),
            };
            if let Some(idx) = existing_idx {
                lock.mods[idx] = record;
            } else {
                lock.mods.push(record);
            }
            Ok(true)
        }
        CustomModSource::DirectUrl => {
            let url = rule
                .download_url
                .as_deref()
                .ok_or_else(|| format!("Custom mod '{}' sem download_url", rule.name))?;
            let filename = url
                .split('/')
                .last()
                .filter(|s| s.ends_with(".jar"))
                .map(|s| s.split('?').next().unwrap_or(s).to_string())
                .unwrap_or_else(|| format!("{}-{}.jar", rule.id, rule.version));

            if let Some(idx) = existing_idx {
                let rec = &lock.mods[idx];
                let existing_file = mods_dir.join(&rec.filename);
                let sha_matches = match (&rule.sha256, &rec.sha256) {
                    (Some(expected), Some(actual)) => expected.eq_ignore_ascii_case(actual),
                    (None, _) => rec.version_number == rule.version,
                    _ => false,
                };
                if sha_matches && existing_file.exists() {
                    return Ok(false);
                }
                if existing_file.exists() {
                    let _ = fs::remove_file(existing_file);
                }
            }

            let dest_path = mods_dir.join(&filename);
            let actual_sha256 = download_custom_url(url, &dest_path).await?;
            if let Some(expected) = &rule.sha256 {
                if !expected.trim().is_empty() && !expected.eq_ignore_ascii_case(&actual_sha256) {
                    let _ = fs::remove_file(&dest_path);
                    return Err(format!("SHA-256 inválido para mod customizado '{}'", rule.name));
                }
            }

            let record = InstalledModRecord {
                id: format!("custom:{}", rule.id),
                name: rule.name.clone(),
                source: "custom".to_string(),
                slug_or_custom_id: rule.id.clone(),
                project_id: None,
                version_id: Some(url.to_string()),
                version_number: rule.version.clone(),
                filename,
                sha512: None,
                sha256: Some(actual_sha256),
                auto_update: rule.auto_update,
                installed_at: Utc::now().to_rfc3339(),
            };
            if let Some(idx) = existing_idx {
                lock.mods[idx] = record;
            } else {
                lock.mods.push(record);
            }
            Ok(true)
        }
        CustomModSource::GithubRelease => {
            let repo = rule
                .github_repo
                .as_deref()
                .ok_or_else(|| format!("Custom mod '{}' sem github_repo", rule.name))?;
            let (tag, asset_name, dl_url) =
                resolve_github_asset(repo, rule.asset_pattern.as_deref()).await?;

            if let Some(idx) = existing_idx {
                let rec = &lock.mods[idx];
                let existing_file = mods_dir.join(&rec.filename);
                if rec.version_number == tag && existing_file.exists() {
                    return Ok(false);
                }
                if existing_file.exists() {
                    let _ = fs::remove_file(existing_file);
                }
            }

            let dest_path = mods_dir.join(&asset_name);
            let actual_sha256 = download_custom_url(&dl_url, &dest_path).await?;
            let record = InstalledModRecord {
                id: format!("custom:{}", rule.id),
                name: rule.name.clone(),
                source: "custom".to_string(),
                slug_or_custom_id: rule.id.clone(),
                project_id: None,
                version_id: Some(dl_url),
                version_number: tag,
                filename: asset_name,
                sha512: None,
                sha256: Some(actual_sha256),
                auto_update: rule.auto_update,
                installed_at: Utc::now().to_rfc3339(),
            };
            if let Some(idx) = existing_idx {
                lock.mods[idx] = record;
            } else {
                lock.mods.push(record);
            }
            Ok(true)
        }
    }
}

pub async fn install_automods_for_new_instance(
    instance: &Instance,
    config: &AppConfig,
    app: Option<&AppHandle>,
) -> Result<ModSyncResult, String> {
    let mut result = ModSyncResult::default();
    let mods_dir = storage::instance_mods_dir(config, &instance.id);
    fs::create_dir_all(&mods_dir).map_err(|e| format!("Erro ao criar pasta mods: {e}"))?;

    if !instance.auto_mods_enabled || instance.loader == ModLoader::Vanilla {
        return Ok(result);
    }

    let manifest = load_effective_manifest(config).await?;
    let mut lock = storage::load_instance_lockfile(config, &instance.id)?;
    let mut installed_project_ids: HashSet<String> = lock
        .mods
        .iter()
        .filter_map(|m| m.project_id.clone())
        .collect();

    let loader_str = instance.loader.as_str();
    let total = manifest.modrinth_mods.len() + manifest.custom_mods.len();
    let mut step = 0usize;

    for rule in &manifest.modrinth_mods {
        step += 1;
        let pct = if total > 0 {
            (step as f32 / total as f32) * 85.0
        } else {
            50.0
        };

        if !rule.auto_install_on_new_version {
            result.skipped.push(format!("{} (auto-install desativado)", rule.name));
            continue;
        }

        if !rule.loaders.is_empty()
            && !rule.loaders.iter().any(|l| l.eq_ignore_ascii_case(loader_str))
        {
            continue;
        }

        emit_progress(
            app,
            "automod",
            &format!("Baixando {} para {}...", rule.name, instance.mc_version),
            pct,
            Some(rule.slug.clone()),
        );

        match modrinth::fetch_best_version(
            &rule.slug,
            loader_str,
            &instance.mc_version,
            rule.pinned_version.as_deref(),
        )
        .await
        {
            Ok(Some(resolved)) => {
                let dest = mods_dir.join(&resolved.filename);
                match modrinth::download_file_verified(
                    &resolved.url,
                    &dest,
                    resolved.sha512.as_deref(),
                )
                .await
                {
                    Ok(sha512) => {
                        installed_project_ids.insert(resolved.project_id.clone());
                        lock.mods.retain(|m| m.slug_or_custom_id != rule.slug);
                        lock.mods.push(InstalledModRecord {
                            id: format!("modrinth:{}", rule.slug),
                            name: rule.name.clone(),
                            source: "modrinth".to_string(),
                            slug_or_custom_id: rule.slug.clone(),
                            project_id: Some(resolved.project_id.clone()),
                            version_id: Some(resolved.version_id.clone()),
                            version_number: resolved.version_number.clone(),
                            filename: resolved.filename.clone(),
                            sha512: Some(sha512),
                            sha256: None,
                            auto_update: rule.auto_update,
                            installed_at: Utc::now().to_rfc3339(),
                        });
                        result
                            .installed
                            .push(format!("{} ({})", rule.name, resolved.version_number));

                        // Install missing required dependencies
                        for dep_pid in resolved.required_project_deps {
                            if installed_project_ids.contains(&dep_pid) {
                                continue;
                            }
                            if let Ok(Some(dep_file)) = modrinth::fetch_best_version(
                                &dep_pid,
                                loader_str,
                                &instance.mc_version,
                                None,
                            )
                            .await
                            {
                                let dep_dest = mods_dir.join(&dep_file.filename);
                                if let Ok(dep_sha) = modrinth::download_file_verified(
                                    &dep_file.url,
                                    &dep_dest,
                                    dep_file.sha512.as_deref(),
                                )
                                .await
                                {
                                    installed_project_ids.insert(dep_file.project_id.clone());
                                    lock.mods.push(InstalledModRecord {
                                        id: format!("modrinth-dep:{}", dep_file.project_id),
                                        name: dep_file.filename.clone(),
                                        source: "modrinth".to_string(),
                                        slug_or_custom_id: dep_file.project_id.clone(),
                                        project_id: Some(dep_file.project_id),
                                        version_id: Some(dep_file.version_id),
                                        version_number: dep_file.version_number.clone(),
                                        filename: dep_file.filename,
                                        sha512: Some(dep_sha),
                                        sha256: None,
                                        auto_update: true,
                                        installed_at: Utc::now().to_rfc3339(),
                                    });
                                    result.installed.push(format!(
                                        "Dependência {} ({})",
                                        dep_pid, dep_file.version_number
                                    ));
                                }
                            }
                        }
                    }
                    Err(e) => result.errors.push(format!("{}: {e}", rule.name)),
                }
            }
            Ok(None) => {
                result.unavailable.push(format!(
                    "{} (sem build para {} {})",
                    rule.name, instance.mc_version, loader_str
                ));
            }
            Err(e) => result.errors.push(format!("{}: {e}", rule.name)),
        }
    }

    // Custom / AI Hub mods
    for rule in &manifest.custom_mods {
        step += 1;
        if !rule.auto_install_on_new_version {
            result
                .skipped
                .push(format!("{} (custom auto-install desativado)", rule.name));
            continue;
        }
        if !custom_mod_matches_instance(rule, instance) {
            continue;
        }

        emit_progress(
            app,
            "ai-hub",
            &format!("Instalando mod custom {}...", rule.name),
            90.0,
            Some(rule.id.clone()),
        );

        let existing_idx = lock
            .mods
            .iter()
            .position(|m| m.source == "custom" && m.slug_or_custom_id == rule.id);

        match install_or_update_custom_rule(rule, &mods_dir, config, existing_idx, &mut lock).await
        {
            Ok(true) => result
                .installed
                .push(format!("{} ({}) [AI Hub]", rule.name, rule.version)),
            Ok(false) => {}
            Err(e) => result.errors.push(format!("{} [AI Hub]: {e}", rule.name)),
        }
    }

    storage::save_instance_lockfile(config, &instance.id, &lock)?;
    emit_progress(app, "automod", "Auto-Mod concluído!", 100.0, None);
    Ok(result)
}

pub async fn prelaunch_sync_and_update_mods(
    instance: &Instance,
    config: &AppConfig,
    app: Option<&AppHandle>,
) -> Result<ModSyncResult, String> {
    let mut result = ModSyncResult::default();
    if instance.loader == ModLoader::Vanilla {
        return Ok(result);
    }

    let mods_dir = storage::instance_mods_dir(config, &instance.id);
    fs::create_dir_all(&mods_dir).map_err(|e| format!("Erro ao acessar pasta mods: {e}"))?;

    emit_progress(
        app,
        "sync",
        "Lendo manifesto Auto-Mod & AI Hub...",
        5.0,
        None,
    );
    let manifest = load_effective_manifest(config).await?;
    let mut lock = storage::load_instance_lockfile(config, &instance.id)?;
    let loader_str = instance.loader.as_str();

    // 1. Modrinth Auto-Update (excluding any mod where rule or record has auto_update == false)
    let mut hashes_to_check: Vec<String> = Vec::new();
    for rec in &lock.mods {
        if rec.source != "modrinth" {
            continue;
        }
        let rule_allows = manifest
            .modrinth_mods
            .iter()
            .find(|r| r.slug.eq_ignore_ascii_case(&rec.slug_or_custom_id))
            .map(|r| r.auto_update && r.pinned_version.is_none())
            .unwrap_or(rec.auto_update);

        if !rule_allows {
            result
                .skipped
                .push(format!("{} (auto-update desativado)", rec.name));
            continue;
        }

        if let Some(h) = &rec.sha512 {
            if mods_dir.join(&rec.filename).exists() {
                hashes_to_check.push(h.clone());
            }
        }
    }

    if !hashes_to_check.is_empty() {
        emit_progress(
            app,
            "sync",
            "Verificando atualizações no Modrinth...",
            12.0,
            None,
        );
        match modrinth::check_batch_updates(&hashes_to_check, loader_str, &instance.mc_version).await
        {
            Ok(updates_map) => {
                for idx in 0..lock.mods.len() {
                    if lock.mods[idx].source != "modrinth" {
                        continue;
                    }
                    let Some(old_sha) = lock.mods[idx].sha512.clone() else {
                        continue;
                    };
                    if let Some(newer) = updates_map.get(&old_sha) {
                        let is_newer = lock.mods[idx].version_id.as_deref()
                            != Some(&newer.version_id)
                            || newer
                                .sha512
                                .as_deref()
                                .map(|s| !s.eq_ignore_ascii_case(&old_sha))
                                .unwrap_or(false);

                        if is_newer {
                            emit_progress(
                                app,
                                "sync",
                                &format!(
                                    "Atualizando {} -> {}...",
                                    lock.mods[idx].name, newer.version_number
                                ),
                                18.0,
                                Some(newer.filename.clone()),
                            );
                            let new_dest = mods_dir.join(&newer.filename);
                            match modrinth::download_file_verified(
                                &newer.url,
                                &new_dest,
                                newer.sha512.as_deref(),
                            )
                            .await
                            {
                                Ok(new_sha) => {
                                    if lock.mods[idx].filename != newer.filename {
                                        let old_path = mods_dir.join(&lock.mods[idx].filename);
                                        if old_path.exists() {
                                            let _ = fs::remove_file(old_path);
                                        }
                                    }
                                    let mod_name = lock.mods[idx].name.clone();
                                    lock.mods[idx].version_id = Some(newer.version_id.clone());
                                    lock.mods[idx].version_number = newer.version_number.clone();
                                    lock.mods[idx].filename = newer.filename.clone();
                                    lock.mods[idx].sha512 = Some(new_sha);
                                    lock.mods[idx].installed_at = Utc::now().to_rfc3339();
                                    result.updated.push(format!(
                                        "{} -> {}",
                                        mod_name, newer.version_number
                                    ));
                                }
                                Err(e) => result.errors.push(format!(
                                    "Erro ao atualizar {}: {e}",
                                    lock.mods[idx].name
                                )),
                            }
                        }
                    }
                }
            }
            Err(e) => result
                .errors
                .push(format!("Aviso Modrinth auto-update: {e}")),
        }
    }

    // 2. AI Mod Hub / Custom Mods Auto-Update & Sync
    emit_progress(
        app,
        "ai-hub",
        "Sincronizando mods customizados (AI Hub)...",
        22.0,
        None,
    );
    for rule in &manifest.custom_mods {
        if !custom_mod_matches_instance(rule, instance) {
            continue;
        }
        let existing_idx = lock
            .mods
            .iter()
            .position(|m| m.source == "custom" && m.slug_or_custom_id == rule.id);

        let should_sync = if existing_idx.is_some() {
            rule.auto_update
        } else {
            rule.auto_install_on_new_version
        };

        if !should_sync {
            if existing_idx.is_some() && !rule.auto_update {
                result
                    .skipped
                    .push(format!("{} (custom auto-update desativado)", rule.name));
            }
            continue;
        }

        match install_or_update_custom_rule(rule, &mods_dir, config, existing_idx, &mut lock).await
        {
            Ok(true) => {
                if existing_idx.is_some() {
                    result
                        .updated
                        .push(format!("{} -> {} [AI Hub]", rule.name, rule.version));
                } else {
                    result
                        .installed
                        .push(format!("{} ({}) [AI Hub]", rule.name, rule.version));
                }
            }
            Ok(false) => {}
            Err(e) => result.errors.push(format!("{} [AI Hub]: {e}", rule.name)),
        }
    }

    storage::save_instance_lockfile(config, &instance.id, &lock)?;
    Ok(result)
}

pub fn list_instance_mods_view(
    config: &AppConfig,
    instance_id: &str,
) -> Result<Vec<InstanceModFileView>, String> {
    let mods_dir = storage::instance_mods_dir(config, instance_id);
    if !mods_dir.exists() {
        return Ok(vec![]);
    }
    let lock = storage::load_instance_lockfile(config, instance_id)?;
    let mut items = Vec::new();

    for entry in fs::read_dir(&mods_dir).map_err(|e| format!("Erro ao listar mods: {e}"))? {
        let entry = entry.map_err(|e| format!("Erro ao ler arquivo de mod: {e}"))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let fname = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        if !fname.ends_with(".jar") {
            continue;
        }
        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        if let Some(rec) = lock.mods.iter().find(|m| m.filename == fname) {
            items.push(InstanceModFileView {
                filename: fname,
                size_bytes,
                source: rec.source.clone(),
                name: rec.name.clone(),
                version_number: rec.version_number.clone(),
                slug_or_custom_id: Some(rec.slug_or_custom_id.clone()),
                auto_update: rec.auto_update,
            });
        } else {
            items.push(InstanceModFileView {
                filename: fname.clone(),
                size_bytes,
                source: "manual".to_string(),
                name: fname,
                version_number: "manual".to_string(),
                slug_or_custom_id: None,
                auto_update: false,
            });
        }
    }

    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_manifest_excludes_essential_from_auto_install_and_update() {
        let manifest = storage::default_manifest();
        let essential = manifest
            .modrinth_mods
            .iter()
            .find(|m| m.slug == "essential")
            .expect("essential rule should exist in default manifest");
        assert!(!essential.auto_install_on_new_version);
        assert!(!essential.auto_update);

        let sodium = manifest
            .modrinth_mods
            .iter()
            .find(|m| m.slug == "sodium")
            .expect("sodium rule should exist");
        assert!(sodium.auto_install_on_new_version);
        assert!(sodium.auto_update);
    }

    #[test]
    fn custom_mod_matches_wildcards_and_specific_targets() {
        let instance = Instance {
            id: "pack-amigos".to_string(),
            name: "Pack Amigos".to_string(),
            mc_version: "1.21.4".to_string(),
            loader: ModLoader::Fabric,
            loader_version: None,
            ram_mb: None,
            auto_mods_enabled: true,
            created_at: "2026-12-17T00:00:00Z".to_string(),
            last_played: None,
        };

        let wildcard_rule = CustomModRule {
            id: "meu-mod".to_string(),
            name: "Meu Mod".to_string(),
            version: "1.0.0".to_string(),
            source_type: CustomModSource::LocalFile,
            local_path: Some("custom-jars/meu-mod.jar".to_string()),
            download_url: None,
            github_repo: None,
            asset_pattern: None,
            sha256: None,
            game_versions: vec!["*".to_string()],
            loaders: vec!["fabric".to_string()],
            target_instances: vec![],
            auto_install_on_new_version: true,
            auto_update: true,
            notes: None,
        };
        assert!(custom_mod_matches_instance(&wildcard_rule, &instance));

        let mismatched_version = CustomModRule {
            game_versions: vec!["1.20.1".to_string()],
            ..wildcard_rule.clone()
        };
        assert!(!custom_mod_matches_instance(&mismatched_version, &instance));

        let mismatched_loader = CustomModRule {
            loaders: vec!["quilt".to_string()],
            ..wildcard_rule.clone()
        };
        assert!(!custom_mod_matches_instance(&mismatched_loader, &instance));

        let specific_instance = CustomModRule {
            target_instances: vec!["pack-amigos".to_string()],
            ..wildcard_rule
        };
        assert!(custom_mod_matches_instance(&specific_instance, &instance));
    }

    #[tokio::test]
    async fn local_custom_mod_detects_sha256_update_and_redeploys() {
        let temp_root = std::env::temp_dir().join(format!("voidcraft_test_{}", uuid::Uuid::new_v4()));
        let ai_hub = temp_root.join("ai-hub");
        let mods_dir = temp_root.join("mods");
        fs::create_dir_all(ai_hub.join("custom-jars")).unwrap();
        fs::create_dir_all(&mods_dir).unwrap();

        let jar_path = ai_hub.join("custom-jars").join("custom-mod.jar");
        fs::write(&jar_path, b"jar-v1-bytes").unwrap();

        let cfg = AppConfig {
            azure_client_id: String::new(),
            ram_mb: 4096,
            jvm_args: String::new(),
            custom_java_path: None,
            ai_hub_dir: ai_hub.to_string_lossy().to_string(),
            remote_manifest_url: None,
            selected_instance_id: None,
            data_dir: temp_root.to_string_lossy().to_string(),
            curseforge_api_key: None,
            launch_mode: "official_launcher".to_string(),
            minecraft_username: None,
        };

        let mut rule = CustomModRule {
            id: "custom-mod".to_string(),
            name: "Custom Mod".to_string(),
            version: "1.0.0".to_string(),
            source_type: CustomModSource::LocalFile,
            local_path: Some("custom-jars/custom-mod.jar".to_string()),
            download_url: None,
            github_repo: None,
            asset_pattern: None,
            sha256: None,
            game_versions: vec!["*".to_string()],
            loaders: vec!["fabric".to_string()],
            target_instances: vec![],
            auto_install_on_new_version: true,
            auto_update: true,
            notes: None,
        };

        let mut lock = InstanceLockfile::default();
        let installed = install_or_update_custom_rule(&rule, &mods_dir, &cfg, None, &mut lock)
            .await
            .unwrap();
        assert!(installed);
        assert_eq!(fs::read(mods_dir.join("custom-mod.jar")).unwrap(), b"jar-v1-bytes");

        // Same file -> no update needed
        let unchanged = install_or_update_custom_rule(&rule, &mods_dir, &cfg, Some(0), &mut lock)
            .await
            .unwrap();
        assert!(!unchanged);

        // AI updates the jar on disk (even without bumping version or with version bump) -> detects SHA-256 change!
        fs::write(&jar_path, b"jar-v2-ai-updated-bytes").unwrap();
        rule.version = "1.0.1".to_string();
        let updated = install_or_update_custom_rule(&rule, &mods_dir, &cfg, Some(0), &mut lock)
            .await
            .unwrap();
        assert!(updated);
        assert_eq!(
            fs::read(mods_dir.join("custom-mod.jar")).unwrap(),
            b"jar-v2-ai-updated-bytes"
        );

        let _ = fs::remove_dir_all(temp_root);
    }
}
