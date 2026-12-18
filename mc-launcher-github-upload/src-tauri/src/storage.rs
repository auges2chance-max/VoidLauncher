use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;

use crate::models::{
    AiManifest, AppConfig, CosmeticsProfile, FriendEntry, Instance, InstanceLockfile,
    MicrosoftAccount, ModLoader, ModrinthModRule,
};

pub fn default_data_dir() -> PathBuf {
    if let Some(appdata) = dirs::data_dir() {
        appdata.join("VoidCraftLauncher")
    } else {
        PathBuf::from("VoidCraftLauncherData")
    }
}

pub fn detect_default_ai_hub_dir(data_dir: &Path) -> PathBuf {
    // Prefer workspace ai-mods-hub when running in dev or inside the project folder
    if let Ok(cwd) = std::env::current_dir() {
        for candidate in [
            cwd.join("ai-mods-hub"),
            cwd.parent().map(|p| p.join("ai-mods-hub")).unwrap_or_default(),
            cwd.join("mc-launcher").join("ai-mods-hub"),
        ] {
            if !candidate.as_os_str().is_empty() && candidate.exists() {
                return candidate;
            }
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent();
        for _ in 0..5 {
            if let Some(dir) = cur {
                let candidate = dir.join("ai-mods-hub");
                if candidate.exists() {
                    return candidate;
                }
                cur = dir.parent();
            }
        }
    }

    data_dir.join("ai-mods-hub")
}

pub fn default_manifest() -> AiManifest {
    AiManifest {
        schema_version: 1,
        updated_at: Utc::now().to_rfc3339(),
        remote_manifest_url: None,
        modrinth_mods: vec![
            ModrinthModRule {
                slug: "fabric-api".to_string(),
                name: "Fabric API".to_string(),
                auto_install_on_new_version: true,
                auto_update: true,
                loaders: vec!["fabric".to_string()],
                pinned_version: None,
                notes: Some("Essencial para mods Fabric".to_string()),
            },
            ModrinthModRule {
                slug: "sodium".to_string(),
                name: "Sodium".to_string(),
                auto_install_on_new_version: true,
                auto_update: true,
                loaders: vec!["fabric".to_string(), "quilt".to_string()],
                pinned_version: None,
                notes: Some("Otimização de renderização".to_string()),
            },
            ModrinthModRule {
                slug: "lithium".to_string(),
                name: "Lithium".to_string(),
                auto_install_on_new_version: true,
                auto_update: true,
                loaders: vec!["fabric".to_string(), "quilt".to_string()],
                pinned_version: None,
                notes: Some("Otimização de física e ticks".to_string()),
            },
            ModrinthModRule {
                slug: "iris".to_string(),
                name: "Iris Shaders".to_string(),
                auto_install_on_new_version: true,
                auto_update: true,
                loaders: vec!["fabric".to_string(), "quilt".to_string()],
                pinned_version: None,
                notes: Some("Suporte a shaders compatível com Sodium".to_string()),
            },
            ModrinthModRule {
                slug: "modmenu".to_string(),
                name: "Mod Menu".to_string(),
                auto_install_on_new_version: true,
                auto_update: true,
                loaders: vec!["fabric".to_string()],
                pinned_version: None,
                notes: Some("Tela de gerenciamento de mods in-game".to_string()),
            },
            ModrinthModRule {
                slug: "ferrite-core".to_string(),
                name: "FerriteCore".to_string(),
                auto_install_on_new_version: true,
                auto_update: true,
                loaders: vec!["fabric".to_string(), "quilt".to_string()],
                pinned_version: None,
                notes: Some("Redução de uso de RAM".to_string()),
            },
            ModrinthModRule {
                slug: "essential".to_string(),
                name: "Essential".to_string(),
                auto_install_on_new_version: false,
                auto_update: false,
                loaders: vec![],
                pinned_version: None,
                notes: Some(
                    "Desativado para não baixar nem atualizar automaticamente em versões novas"
                        .to_string(),
                ),
            },
        ],
        custom_mods: vec![],
    }
}

pub fn ensure_dirs(config: &AppConfig) -> Result<(), String> {
    let data = Path::new(&config.data_dir);
    fs::create_dir_all(data).map_err(|e| format!("Falha ao criar data_dir: {e}"))?;
    fs::create_dir_all(data.join("instances"))
        .map_err(|e| format!("Falha ao criar pasta instances: {e}"))?;
    fs::create_dir_all(data.join("libraries"))
        .map_err(|e| format!("Falha ao criar pasta libraries: {e}"))?;
    fs::create_dir_all(data.join("assets").join("indexes"))
        .map_err(|e| format!("Falha ao criar pasta assets/indexes: {e}"))?;
    fs::create_dir_all(data.join("assets").join("objects"))
        .map_err(|e| format!("Falha ao criar pasta assets/objects: {e}"))?;
    fs::create_dir_all(data.join("versions"))
        .map_err(|e| format!("Falha ao criar pasta versions: {e}"))?;
    fs::create_dir_all(data.join("runtimes"))
        .map_err(|e| format!("Falha ao criar pasta runtimes: {e}"))?;

    let ai_hub = Path::new(&config.ai_hub_dir);
    fs::create_dir_all(ai_hub.join("custom-jars"))
        .map_err(|e| format!("Falha ao criar ai-mods-hub/custom-jars: {e}"))?;

    let manifest_path = ai_hub.join("automod-manifest.json");
    if !manifest_path.exists() {
        let manifest = default_manifest();
        let json = serde_json::to_string_pretty(&manifest)
            .map_err(|e| format!("Erro ao serializar manifesto padrão: {e}"))?;
        fs::write(&manifest_path, json)
            .map_err(|e| format!("Erro ao gravar manifesto padrão: {e}"))?;
    }

    Ok(())
}

pub fn load_config() -> Result<AppConfig, String> {
    let data_dir = default_data_dir();
    fs::create_dir_all(&data_dir).map_err(|e| format!("Falha ao criar data_dir: {e}"))?;
    let cfg_path = data_dir.join("config.json");

    if cfg_path.exists() {
        let raw = fs::read_to_string(&cfg_path)
            .map_err(|e| format!("Erro ao ler config.json: {e}"))?;
        let mut cfg: AppConfig =
            serde_json::from_str(&raw).map_err(|e| format!("config.json inválido: {e}"))?;
        if cfg.data_dir.trim().is_empty() {
            cfg.data_dir = data_dir.to_string_lossy().to_string();
        }
        if cfg.ai_hub_dir.trim().is_empty() {
            cfg.ai_hub_dir = detect_default_ai_hub_dir(&data_dir)
                .to_string_lossy()
                .to_string();
        }
        ensure_dirs(&cfg)?;
        return Ok(cfg);
    }

    let ai_hub = detect_default_ai_hub_dir(&data_dir);
    let cfg = AppConfig {
        azure_client_id: String::new(),
        ram_mb: 4096,
        jvm_args: "-XX:+UseG1GC -XX:+UnlockExperimentalVMOptions -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 -XX:MaxGCPauseMillis=50".to_string(),
        custom_java_path: None,
        ai_hub_dir: ai_hub.to_string_lossy().to_string(),
        remote_manifest_url: None,
        selected_instance_id: Some("latest-fabric-1-21-4".to_string()),
        data_dir: data_dir.to_string_lossy().to_string(),
        curseforge_api_key: None,
        launch_mode: "official_launcher".to_string(),
        minecraft_username: None,
    };

    ensure_dirs(&cfg)?;
    save_config(&cfg)?;
    Ok(cfg)
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    ensure_dirs(cfg)?;
    let cfg_path = Path::new(&cfg.data_dir).join("config.json");
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Erro ao serializar config: {e}"))?;
    fs::write(cfg_path, json).map_err(|e| format!("Erro ao salvar config.json: {e}"))
}

pub fn instance_dir(cfg: &AppConfig, instance_id: &str) -> PathBuf {
    Path::new(&cfg.data_dir).join("instances").join(instance_id)
}

pub fn instance_mods_dir(cfg: &AppConfig, instance_id: &str) -> PathBuf {
    instance_dir(cfg, instance_id).join("mods")
}

pub fn load_instances(cfg: &AppConfig) -> Result<Vec<Instance>, String> {
    let path = Path::new(&cfg.data_dir).join("instances.json");
    if !path.exists() {
        let initial = vec![Instance {
            id: "latest-fabric-1-21-4".to_string(),
            name: "Latest Release".to_string(),
            mc_version: "1.21.4".to_string(),
            loader: ModLoader::Fabric,
            loader_version: None,
            ram_mb: None,
            auto_mods_enabled: true,
            created_at: Utc::now().to_rfc3339(),
            last_played: None,
        }];
        fs::create_dir_all(instance_mods_dir(cfg, &initial[0].id))
            .map_err(|e| format!("Erro ao criar pasta da instância inicial: {e}"))?;
        save_instances(cfg, &initial)?;
        return Ok(initial);
    }

    let raw = fs::read_to_string(&path).map_err(|e| format!("Erro ao ler instances.json: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("instances.json inválido: {e}"))
}

pub fn save_instances(cfg: &AppConfig, instances: &[Instance]) -> Result<(), String> {
    let path = Path::new(&cfg.data_dir).join("instances.json");
    let json = serde_json::to_string_pretty(instances)
        .map_err(|e| format!("Erro ao serializar instances: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Erro ao salvar instances.json: {e}"))
}

pub fn load_account(cfg: &AppConfig) -> Result<Option<MicrosoftAccount>, String> {
    let path = Path::new(&cfg.data_dir).join("account.json");
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path).map_err(|e| format!("Erro ao ler account.json: {e}"))?;
    let acc: MicrosoftAccount =
        serde_json::from_str(&raw).map_err(|e| format!("account.json inválido: {e}"))?;
    Ok(Some(acc))
}

pub fn save_account(cfg: &AppConfig, account: Option<&MicrosoftAccount>) -> Result<(), String> {
    let path = Path::new(&cfg.data_dir).join("account.json");
    match account {
        Some(acc) => {
            let json = serde_json::to_string_pretty(acc)
                .map_err(|e| format!("Erro ao serializar conta: {e}"))?;
            fs::write(path, json).map_err(|e| format!("Erro ao salvar account.json: {e}"))
        }
        None => {
            if path.exists() {
                fs::remove_file(path).map_err(|e| format!("Erro ao remover account.json: {e}"))?;
            }
            Ok(())
        }
    }
}

pub fn load_local_manifest(cfg: &AppConfig) -> Result<AiManifest, String> {
    ensure_dirs(cfg)?;
    let path = Path::new(&cfg.ai_hub_dir).join("automod-manifest.json");
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Erro ao ler automod-manifest.json: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("automod-manifest.json inválido: {e}"))
}

pub fn save_local_manifest(cfg: &AppConfig, manifest: &AiManifest) -> Result<(), String> {
    ensure_dirs(cfg)?;
    let mut updated = manifest.clone();
    updated.updated_at = Utc::now().to_rfc3339();
    let path = Path::new(&cfg.ai_hub_dir).join("automod-manifest.json");
    let json = serde_json::to_string_pretty(&updated)
        .map_err(|e| format!("Erro ao serializar manifesto: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Erro ao salvar automod-manifest.json: {e}"))
}

pub fn load_instance_lockfile(cfg: &AppConfig, instance_id: &str) -> Result<InstanceLockfile, String> {
    let path = instance_dir(cfg, instance_id).join("instance-mods.lock.json");
    if !path.exists() {
        return Ok(InstanceLockfile::default());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Erro ao ler lockfile da instância: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("Lockfile inválido: {e}"))
}

pub fn save_instance_lockfile(
    cfg: &AppConfig,
    instance_id: &str,
    lock: &InstanceLockfile,
) -> Result<(), String> {
    let dir = instance_dir(cfg, instance_id);
    fs::create_dir_all(&dir).map_err(|e| format!("Erro ao criar pasta da instância: {e}"))?;
    let path = dir.join("instance-mods.lock.json");
    let json = serde_json::to_string_pretty(lock)
        .map_err(|e| format!("Erro ao serializar lockfile: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Erro ao salvar lockfile: {e}"))
}

pub fn load_friends(cfg: &AppConfig) -> Result<Vec<FriendEntry>, String> {
    let path = Path::new(&cfg.data_dir).join("friends.json");
    if !path.exists() {
        return Ok(vec![]);
    }
    let raw = fs::read_to_string(&path).map_err(|e| format!("Erro ao ler friends.json: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("friends.json inválido: {e}"))
}

pub fn save_friends(cfg: &AppConfig, friends: &[FriendEntry]) -> Result<(), String> {
    let path = Path::new(&cfg.data_dir).join("friends.json");
    let json = serde_json::to_string_pretty(friends)
        .map_err(|e| format!("Erro ao serializar amigos: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Erro ao salvar friends.json: {e}"))
}

pub fn default_cosmetics_profile() -> CosmeticsProfile {
    CosmeticsProfile {
        enabled: true,
        cape: "void_nebula".to_string(),
        wings: "none".to_string(),
        hat: "none".to_string(),
        aura_color: "#a855f7".to_string(),
        custom_cape_url: None,
        updated_at: Utc::now().to_rfc3339(),
    }
}

pub fn load_cosmetics(cfg: &AppConfig) -> Result<CosmeticsProfile, String> {
    let path = Path::new(&cfg.data_dir).join("cosmetics-profile.json");
    if !path.exists() {
        return Ok(default_cosmetics_profile());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Erro ao ler cosmetics-profile.json: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("cosmetics-profile.json inválido: {e}"))
}

pub fn save_cosmetics(cfg: &AppConfig, profile: &CosmeticsProfile) -> Result<CosmeticsProfile, String> {
    ensure_dirs(cfg)?;
    let mut updated = profile.clone();
    updated.updated_at = Utc::now().to_rfc3339();
    let json = serde_json::to_string_pretty(&updated)
        .map_err(|e| format!("Erro ao serializar cosméticos: {e}"))?;

    let data_path = Path::new(&cfg.data_dir).join("cosmetics-profile.json");
    fs::write(data_path, &json).map_err(|e| format!("Erro ao salvar cosmetics-profile.json: {e}"))?;

    // Mirror into AI Hub so future custom cosmetic mods / AI assistants can read it directly
    let ai_hub_path = Path::new(&cfg.ai_hub_dir).join("voidcraft-cosmetics.json");
    let _ = fs::write(ai_hub_path, &json);

    Ok(updated)
}
