pub mod auth;
pub mod automod;
pub mod curseforge;
pub mod minecraft;
pub mod models;
pub mod modrinth;
pub mod news;
pub mod official_launcher;
pub mod storage;

use std::fs;
use std::path::Path;

use chrono::Utc;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::auth::DeviceLoginPollResult;
use crate::minecraft::LoaderVersionItem;
use crate::models::{
    AiManifest, AppConfig, CosmeticsProfile, CreateInstanceRequest, CreateInstanceResponse,
    DeviceCodeStartResponse, FriendEntry, InstallStoreModRequest, InstallStoreModResponse,
    Instance, InstanceModFileView, McVersionItem, MicrosoftAccount, ModLoader, ModSyncResult,
    ModrinthSearchHit, OfficialNewsItem, PatchNoteDetail, SkinTextureResult, StoreModItem,
    StoreModVersion,
};

#[tauri::command]
fn get_config() -> Result<AppConfig, String> {
    storage::load_config()
}

#[tauri::command]
fn save_config_cmd(config: AppConfig) -> Result<AppConfig, String> {
    storage::save_config(&config)?;
    Ok(config)
}

#[tauri::command]
fn open_path_in_explorer(app: AppHandle, path: String) -> Result<(), String> {
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| format!("Não foi possível abrir o diretório: {e}"))
}

#[tauri::command]
fn open_ai_hub_folder(app: AppHandle) -> Result<(), String> {
    let cfg = storage::load_config()?;
    storage::ensure_dirs(&cfg)?;
    app.opener()
        .open_path(&cfg.ai_hub_dir, None::<&str>)
        .map_err(|e| format!("Não foi possível abrir pasta AI Hub: {e}"))
}

#[tauri::command]
fn open_instance_folder(app: AppHandle, instance_id: String) -> Result<(), String> {
    let cfg = storage::load_config()?;
    let dir = storage::instance_dir(&cfg, &instance_id);
    fs::create_dir_all(&dir).map_err(|e| format!("Erro ao criar pasta da instância: {e}"))?;
    app.opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| format!("Não foi possível abrir pasta da instância: {e}"))
}

#[tauri::command]
fn get_account() -> Result<Option<MicrosoftAccount>, String> {
    let cfg = storage::load_config()?;
    storage::load_account(&cfg)
}

#[tauri::command]
async fn login_microsoft_web_cmd(
    app: AppHandle,
    login_state: tauri::State<'_, auth::AuthLoginState>,
) -> Result<MicrosoftAccount, String> {
    let mut cfg = storage::load_config()?;
    let acc = auth::login_with_microsoft_browser(app, &cfg.azure_client_id, &login_state).await?;
    storage::save_account(&cfg, Some(&acc))?;
    cfg.launch_mode = "direct".to_string();
    cfg.minecraft_username = Some(acc.username.clone());
    storage::save_config(&cfg)?;
    Ok(acc)
}

#[tauri::command]
fn cancel_microsoft_login_cmd(login_state: tauri::State<'_, auth::AuthLoginState>) {
    auth::cancel_browser_login(&login_state);
}

#[tauri::command]
async fn start_microsoft_login(client_id: String) -> Result<DeviceCodeStartResponse, String> {
    auth::start_device_login(&client_id).await
}

#[tauri::command]
async fn poll_microsoft_login(
    client_id: String,
    device_code: String,
) -> Result<DeviceLoginPollResult, String> {
    let res = auth::poll_device_login_step(&client_id, &device_code).await?;
    if res.status == "authorized" {
        if let Some(acc) = &res.account {
            let cfg = storage::load_config()?;
            storage::save_account(&cfg, Some(acc))?;
        }
    }
    Ok(res)
}

#[tauri::command]
async fn refresh_account_cmd() -> Result<MicrosoftAccount, String> {
    let cfg = storage::load_config()?;
    let current = storage::load_account(&cfg)?
        .ok_or_else(|| "Nenhuma conta Microsoft conectada.".to_string())?;
    let refreshed = auth::refresh_microsoft_account(&cfg.azure_client_id, &current.refresh_token).await?;
    storage::save_account(&cfg, Some(&refreshed))?;
    Ok(refreshed)
}

#[tauri::command]
fn logout_account_cmd() -> Result<(), String> {
    let cfg = storage::load_config()?;
    storage::save_account(&cfg, None)
}

#[tauri::command]
async fn fetch_mc_versions_cmd() -> Result<Vec<McVersionItem>, String> {
    minecraft::fetch_mc_versions().await
}

#[tauri::command]
async fn fetch_loader_versions_cmd(
    loader: ModLoader,
    mc_version: String,
) -> Result<Vec<LoaderVersionItem>, String> {
    minecraft::fetch_loader_versions(&loader, &mc_version).await
}

#[tauri::command]
fn list_instances_cmd() -> Result<Vec<Instance>, String> {
    let cfg = storage::load_config()?;
    storage::load_instances(&cfg)
}

#[tauri::command]
fn select_instance_cmd(instance_id: String) -> Result<(), String> {
    let mut cfg = storage::load_config()?;
    cfg.selected_instance_id = Some(instance_id);
    storage::save_config(&cfg)
}

#[tauri::command]
async fn create_instance_with_automods(
    req: CreateInstanceRequest,
    app: AppHandle,
) -> Result<CreateInstanceResponse, String> {
    let mut cfg = storage::load_config()?;
    let mut instances = storage::load_instances(&cfg)?;

    let slug_base: String = req
        .name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string();

    let id = if slug_base.is_empty() {
        format!("mc-{}", uuid::Uuid::new_v4().to_string().split('-').next().unwrap_or("inst"))
    } else if instances.iter().any(|i| i.id == slug_base) {
        format!("{slug_base}-{}", &uuid::Uuid::new_v4().to_string()[..4])
    } else {
        slug_base
    };

    let instance = Instance {
        id: id.clone(),
        name: req.name.trim().to_string(),
        mc_version: req.mc_version.trim().to_string(),
        loader: req.loader,
        loader_version: req.loader_version.filter(|s| !s.trim().is_empty()),
        ram_mb: req.ram_mb,
        auto_mods_enabled: req.auto_mods_enabled,
        created_at: Utc::now().to_rfc3339(),
        last_played: None,
    };

    fs::create_dir_all(storage::instance_mods_dir(&cfg, &id))
        .map_err(|e| format!("Erro ao criar diretório da instância: {e}"))?;

    instances.push(instance.clone());
    storage::save_instances(&cfg, &instances)?;

    cfg.selected_instance_id = Some(id.clone());
    storage::save_config(&cfg)?;

    let sync_result =
        automod::install_automods_for_new_instance(&instance, &cfg, Some(&app)).await?;

    Ok(CreateInstanceResponse {
        instance,
        sync_result,
    })
}

#[tauri::command]
fn delete_instance_cmd(instance_id: String) -> Result<(), String> {
    let mut cfg = storage::load_config()?;
    let mut instances = storage::load_instances(&cfg)?;
    if instances.len() <= 1 {
        return Err("Mantenha pelo menos uma instalação no launcher.".to_string());
    }
    instances.retain(|i| i.id != instance_id);
    storage::save_instances(&cfg, &instances)?;

    if cfg.selected_instance_id.as_deref() == Some(&instance_id) {
        cfg.selected_instance_id = instances.first().map(|i| i.id.clone());
        storage::save_config(&cfg)?;
    }

    let dir = storage::instance_dir(&cfg, &instance_id);
    if dir.exists() {
        let _ = fs::remove_dir_all(dir);
    }
    Ok(())
}

#[tauri::command]
async fn get_ai_manifest_cmd() -> Result<AiManifest, String> {
    let cfg = storage::load_config()?;
    storage::load_local_manifest(&cfg)
}

#[tauri::command]
fn save_ai_manifest_cmd(manifest: AiManifest) -> Result<AiManifest, String> {
    let cfg = storage::load_config()?;
    storage::save_local_manifest(&cfg, &manifest)?;
    storage::load_local_manifest(&cfg)
}

#[tauri::command]
async fn search_modrinth_cmd(
    query: String,
    loader: Option<String>,
    game_version: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<ModrinthSearchHit>, String> {
    modrinth::search_mods(
        &query,
        loader.as_deref(),
        game_version.as_deref(),
        limit.unwrap_or(12),
    )
    .await
}

#[tauri::command]
async fn sync_instance_mods_cmd(instance_id: String, app: AppHandle) -> Result<ModSyncResult, String> {
    let cfg = storage::load_config()?;
    let instances = storage::load_instances(&cfg)?;
    let instance = instances
        .into_iter()
        .find(|i| i.id == instance_id)
        .ok_or_else(|| "Instância não encontrada.".to_string())?;
    automod::prelaunch_sync_and_update_mods(&instance, &cfg, Some(&app)).await
}

#[tauri::command]
fn list_instance_mods_cmd(instance_id: String) -> Result<Vec<InstanceModFileView>, String> {
    let cfg = storage::load_config()?;
    automod::list_instance_mods_view(&cfg, &instance_id)
}

#[tauri::command]
fn toggle_instance_mod_auto_update(
    instance_id: String,
    slug_or_id: String,
    auto_update: bool,
) -> Result<(), String> {
    let cfg = storage::load_config()?;
    let mut lock = storage::load_instance_lockfile(&cfg, &instance_id)?;
    for m in &mut lock.mods {
        if m.slug_or_custom_id == slug_or_id {
            m.auto_update = auto_update;
        }
    }
    storage::save_instance_lockfile(&cfg, &instance_id, &lock)
}

#[tauri::command]
fn delete_instance_mod_cmd(instance_id: String, filename: String) -> Result<(), String> {
    let cfg = storage::load_config()?;
    let file_path = storage::instance_mods_dir(&cfg, &instance_id).join(&filename);
    if Path::new(&file_path).exists() {
        fs::remove_file(&file_path).map_err(|e| format!("Erro ao remover mod: {e}"))?;
    }
    let mut lock = storage::load_instance_lockfile(&cfg, &instance_id)?;
    lock.mods.retain(|m| m.filename != filename);
    storage::save_instance_lockfile(&cfg, &instance_id, &lock)
}

#[tauri::command]
fn open_official_launcher_cmd() -> Result<(), String> {
    official_launcher::open_official_minecraft_launcher()
}

#[tauri::command]
async fn launch_instance_cmd(instance_id: String, app: AppHandle) -> Result<(), String> {
    let cfg = storage::load_config()?;
    let mut instances = storage::load_instances(&cfg)?;
    let idx = instances
        .iter()
        .position(|i| i.id == instance_id)
        .ok_or_else(|| "Instância selecionada não encontrada.".to_string())?;

    instances[idx].last_played = Some(Utc::now().to_rfc3339());
    storage::save_instances(&cfg, &instances)?;
    let instance = instances[idx].clone();

    if cfg.launch_mode != "direct" {
        return official_launcher::prepare_and_launch_via_official_launcher(&instance, &cfg, app)
            .await;
    }

    let mut account = storage::load_account(&cfg)?
        .ok_or_else(|| "Entre com uma conta Microsoft original na aba Skins antes de jogar.".to_string())?;

    // Refresh Microsoft/MC token automatically if expiring within 10 minutes
    if Utc::now().timestamp() + 600 >= account.expires_at {
        if !account.refresh_token.is_empty()
            && !auth::effective_client_id(&cfg.azure_client_id).is_empty()
        {
            account = auth::refresh_microsoft_account(&cfg.azure_client_id, &account.refresh_token)
                .await?;
            storage::save_account(&cfg, Some(&account))?;
        }
    }

    minecraft::prepare_and_launch_instance(&instance, &account, &cfg, app).await
}

#[tauri::command]
async fn fetch_official_news_cmd(limit: Option<usize>) -> Result<Vec<OfficialNewsItem>, String> {
    news::fetch_official_mc_news(limit.unwrap_or(12)).await
}

#[tauri::command]
async fn fetch_patch_note_detail_cmd(content_path: String) -> Result<PatchNoteDetail, String> {
    news::fetch_patch_note_detail(&content_path).await
}

#[tauri::command]
async fn search_mod_store_cmd(
    source: String,
    query: String,
    loader: Option<String>,
    game_version: Option<String>,
    sort: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<StoreModItem>, String> {
    let cfg = storage::load_config()?;
    let lim = limit.unwrap_or(14);
    let s = source.trim().to_lowercase();

    if s == "modrinth" {
        return modrinth::search_store_mods(
            &query,
            loader.as_deref(),
            game_version.as_deref(),
            sort.as_deref(),
            lim,
        )
        .await;
    }
    if s == "curseforge" {
        return curseforge::search_mods(
            &query,
            loader.as_deref(),
            game_version.as_deref(),
            sort.as_deref(),
            lim,
            cfg.curseforge_api_key.as_deref(),
        )
        .await;
    }

    // Query Modrinth & CurseForge in parallel and interleave results
    let (mr_res, cf_res) = tokio::join!(
        modrinth::search_store_mods(
            &query,
            loader.as_deref(),
            game_version.as_deref(),
            sort.as_deref(),
            lim / 2 + 2
        ),
        curseforge::search_mods(
            &query,
            loader.as_deref(),
            game_version.as_deref(),
            sort.as_deref(),
            lim / 2 + 2,
            cfg.curseforge_api_key.as_deref()
        )
    );

    let mr = mr_res.unwrap_or_default();
    let cf = cf_res.unwrap_or_default();

    let mut merged = Vec::new();
    let max_len = mr.len().max(cf.len());
    for i in 0..max_len {
        if let Some(item) = mr.get(i) {
            merged.push(item.clone());
        }
        if let Some(item) = cf.get(i) {
            merged.push(item.clone());
        }
    }
    merged.truncate(lim);
    Ok(merged)
}

#[tauri::command]
async fn fetch_mod_versions_cmd(
    source: String,
    mod_id: String,
    loader: Option<String>,
    game_version: Option<String>,
) -> Result<Vec<StoreModVersion>, String> {
    let cfg = storage::load_config()?;
    if source.eq_ignore_ascii_case("curseforge") {
        curseforge::list_mod_files(
            &mod_id,
            loader.as_deref(),
            game_version.as_deref(),
            cfg.curseforge_api_key.as_deref(),
        )
        .await
    } else {
        modrinth::list_project_versions(&mod_id, loader.as_deref(), game_version.as_deref()).await
    }
}

#[tauri::command]
async fn install_store_mod_cmd(req: InstallStoreModRequest) -> Result<InstallStoreModResponse, String> {
    let cfg = storage::load_config()?;
    let instances = storage::load_instances(&cfg)?;
    let instance = instances
        .into_iter()
        .find(|i| i.id == req.instance_id)
        .ok_or_else(|| "Instância destino não encontrada.".to_string())?;

    if instance.loader == ModLoader::Vanilla {
        return Err("A instância selecionada é Vanilla. Crie ou selecione uma instância Fabric/Quilt para instalar mods.".to_string());
    }

    if req.source.eq_ignore_ascii_case("curseforge") {
        curseforge::install_curseforge_mod(
            &instance,
            &req.mod_id,
            &req.slug,
            &req.mod_name,
            req.version_id.as_deref(),
            &cfg,
        )
        .await
    } else {
        let target = if req.slug.trim().is_empty() {
            &req.mod_id
        } else {
            &req.slug
        };
        modrinth::install_modrinth_mod(
            &instance,
            target,
            &req.mod_name,
            req.version_id.as_deref(),
            &cfg,
        )
        .await
    }
}

#[tauri::command]
fn list_friends_cmd() -> Result<Vec<FriendEntry>, String> {
    let cfg = storage::load_config()?;
    storage::load_friends(&cfg)
}

#[tauri::command]
fn add_friend_cmd(username: String, note: Option<String>) -> Result<Vec<FriendEntry>, String> {
    let clean = username.trim();
    if clean.is_empty() {
        return Err("Informe o nick do jogador.".to_string());
    }
    let cfg = storage::load_config()?;
    let mut list = storage::load_friends(&cfg)?;
    if list.iter().any(|f| f.username.eq_ignore_ascii_case(clean)) {
        return Ok(list);
    }
    list.push(FriendEntry {
        id: uuid::Uuid::new_v4().to_string(),
        username: clean.to_string(),
        note: note.filter(|s| !s.trim().is_empty()),
        added_at: Utc::now().to_rfc3339(),
    });
    storage::save_friends(&cfg, &list)?;
    Ok(list)
}

#[tauri::command]
fn remove_friend_cmd(id: String) -> Result<Vec<FriendEntry>, String> {
    let cfg = storage::load_config()?;
    let mut list = storage::load_friends(&cfg)?;
    list.retain(|f| f.id != id);
    storage::save_friends(&cfg, &list)?;
    Ok(list)
}

#[tauri::command]
fn get_cosmetics_cmd() -> Result<CosmeticsProfile, String> {
    let cfg = storage::load_config()?;
    storage::load_cosmetics(&cfg)
}

#[tauri::command]
fn save_cosmetics_cmd(profile: CosmeticsProfile) -> Result<CosmeticsProfile, String> {
    let cfg = storage::load_config()?;
    storage::save_cosmetics(&cfg, &profile)
}

#[tauri::command]
async fn fetch_minecraft_skin_cmd(
    username_or_uuid: Option<String>,
    direct_skin_url: Option<String>,
) -> Result<SkinTextureResult, String> {
    minecraft::fetch_minecraft_skin_texture(
        username_or_uuid.as_deref(),
        direct_skin_url.as_deref(),
    )
    .await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(auth::AuthLoginState::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config_cmd,
            open_path_in_explorer,
            open_ai_hub_folder,
            open_instance_folder,
            get_account,
            login_microsoft_web_cmd,
            cancel_microsoft_login_cmd,
            start_microsoft_login,
            poll_microsoft_login,
            refresh_account_cmd,
            logout_account_cmd,
            fetch_mc_versions_cmd,
            fetch_loader_versions_cmd,
            list_instances_cmd,
            select_instance_cmd,
            create_instance_with_automods,
            delete_instance_cmd,
            get_ai_manifest_cmd,
            save_ai_manifest_cmd,
            search_modrinth_cmd,
            sync_instance_mods_cmd,
            list_instance_mods_cmd,
            toggle_instance_mod_auto_update,
            delete_instance_mod_cmd,
            open_official_launcher_cmd,
            launch_instance_cmd,
            fetch_official_news_cmd,
            fetch_patch_note_detail_cmd,
            search_mod_store_cmd,
            fetch_mod_versions_cmd,
            install_store_mod_cmd,
            list_friends_cmd,
            add_friend_cmd,
            remove_friend_cmd,
            get_cosmetics_cmd,
            save_cosmetics_cmd,
            fetch_minecraft_skin_cmd,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
