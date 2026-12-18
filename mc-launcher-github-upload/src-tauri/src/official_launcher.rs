use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::Utc;
use reqwest::Client;
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Emitter};

use crate::automod;
use crate::minecraft;
use crate::models::{AppConfig, Instance, LaunchProgressEvent, ModLoader};
use crate::storage;

const USER_AGENT: &str = "VoidCraftLauncher/1.0.0";

fn emit_progress(app: &AppHandle, stage: &str, message: &str, progress: f32) {
    let _ = app.emit(
        "launch-progress",
        LaunchProgressEvent {
            stage: stage.to_string(),
            message: message.to_string(),
            progress,
            detail: None,
        },
    );
}

pub fn official_minecraft_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".minecraft")
}

async fn install_loader_profile_into_official_mc(
    instance: &Instance,
    mc_dir: &Path,
) -> Result<String, String> {
    if instance.loader == ModLoader::Vanilla {
        return Ok(instance.mc_version.clone());
    }
    if instance.loader == ModLoader::NeoForge {
        return Err(
            "NeoForge automático no Launcher Oficial ainda não é suportado; use Fabric ou Quilt."
                .to_string(),
        );
    }

    let loader_ver = match &instance.loader_version {
        Some(v) if !v.trim().is_empty() => v.clone(),
        _ => {
            let list = minecraft::fetch_loader_versions(&instance.loader, &instance.mc_version).await?;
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
        _ => return Ok(instance.mc_version.clone()),
    };

    let client = Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| format!("Falha ao inicializar HTTP: {e}"))?;

    let resp = client
        .get(&profile_url)
        .send()
        .await
        .map_err(|e| format!("Erro ao baixar perfil do {}: {e}", instance.loader.display_name()))?;
    if !resp.status().is_success() {
        return Err(format!(
            "{} retornou status {} para Minecraft {}.",
            instance.loader.display_name(),
            resp.status(),
            instance.mc_version
        ));
    }

    let text = resp
        .text()
        .await
        .map_err(|e| format!("Erro ao ler JSON do modloader: {e}"))?;
    let parsed: Value =
        serde_json::from_str(&text).map_err(|e| format!("JSON do modloader inválido: {e}"))?;

    let version_id = parsed
        .get("id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            format!(
                "{}-loader-{}-{}",
                instance.loader.as_str(),
                loader_ver,
                instance.mc_version
            )
        });

    let ver_dir = mc_dir.join("versions").join(&version_id);
    fs::create_dir_all(&ver_dir)
        .map_err(|e| format!("Erro ao criar pasta da versão em .minecraft: {e}"))?;
    let json_path = ver_dir.join(format!("{version_id}.json"));
    fs::write(&json_path, text)
        .map_err(|e| format!("Erro ao salvar perfil do modloader: {e}"))?;

    Ok(version_id)
}

pub fn upsert_profile_in_file(
    profiles_path: &Path,
    instance: &Instance,
    version_id: &str,
    game_dir: &Path,
    ram_mb: u32,
    jvm_args: &str,
) -> Result<(), String> {
    let mut root: Value = if profiles_path.exists() {
        let raw = fs::read_to_string(profiles_path)
            .map_err(|e| format!("Erro ao ler '{}': {e}", profiles_path.display()))?;
        serde_json::from_str(&raw).unwrap_or_else(|_| json!({ "profiles": {} }))
    } else {
        json!({ "profiles": {} })
    };

    if !root.is_object() {
        root = json!({ "profiles": {} });
    }

    let obj = root.as_object_mut().unwrap();
    if !obj.get("profiles").map(|v| v.is_object()).unwrap_or(false) {
        obj.insert("profiles".to_string(), Value::Object(Map::new()));
    }

    let profile_key = format!("voidcraft-{}", instance.id);
    let ram = instance.ram_mb.unwrap_or(ram_mb).max(1024);
    let java_args = format!("-Xmx{}M {}", ram, jvm_args.trim()).trim().to_string();

    let profile_val = json!({
        "name": format!("VoidCraft • {}", instance.name),
        "type": "custom",
        "created": instance.created_at,
        "lastUsed": Utc::now().to_rfc3339(),
        "lastVersionId": version_id,
        "gameDir": game_dir.to_string_lossy().to_string(),
        "javaArgs": java_args,
        "icon": "Obsidian"
    });

    if let Some(profiles_map) = obj.get_mut("profiles").and_then(|v| v.as_object_mut()) {
        profiles_map.insert(profile_key, profile_val);
    }

    if let Some(parent) = profiles_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Erro ao criar pasta .minecraft: {e}"))?;
    }
    let out = serde_json::to_string_pretty(&root)
        .map_err(|e| format!("Erro ao serializar launcher_profiles.json: {e}"))?;
    fs::write(profiles_path, out)
        .map_err(|e| format!("Erro ao salvar '{}': {e}", profiles_path.display()))
}

pub fn upsert_official_profiles(
    mc_dir: &Path,
    instance: &Instance,
    version_id: &str,
    game_dir: &Path,
    ram_mb: u32,
    jvm_args: &str,
) -> Result<(), String> {
    let main_profiles = mc_dir.join("launcher_profiles.json");
    upsert_profile_in_file(
        &main_profiles,
        instance,
        version_id,
        game_dir,
        ram_mb,
        jvm_args,
    )?;

    let store_profiles = mc_dir.join("launcher_profiles_microsoft_store.json");
    if store_profiles.exists() {
        upsert_profile_in_file(
            &store_profiles,
            instance,
            version_id,
            game_dir,
            ram_mb,
            jvm_args,
        )?;
    }
    Ok(())
}

pub fn open_official_minecraft_launcher() -> Result<(), String> {
    let candidates = [
        r"C:\XboxGames\Minecraft Launcher\Content\Minecraft.exe",
        r"C:\Program Files (x86)\Minecraft Launcher\MinecraftLauncher.exe",
        r"C:\Program Files\Minecraft Launcher\MinecraftLauncher.exe",
    ];

    for exe in candidates {
        if Path::new(exe).exists() {
            Command::new(exe)
                .spawn()
                .map_err(|e| format!("Falha ao abrir Minecraft Launcher ({exe}): {e}"))?;
            return Ok(());
        }
    }

    Command::new("explorer.exe")
        .arg(r"shell:AppsFolder\Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft")
        .spawn()
        .map_err(|e| format!("Não foi possível abrir o Minecraft Launcher Oficial: {e}"))?;
    Ok(())
}

pub async fn prepare_and_launch_via_official_launcher(
    instance: &Instance,
    config: &AppConfig,
    app: AppHandle,
) -> Result<(), String> {
    emit_progress(
        &app,
        "sync",
        "Sincronizando Auto-Mods e AI Mod Hub antes de abrir...",
        8.0,
    );
    let _ = automod::prelaunch_sync_and_update_mods(instance, config, Some(&app)).await?;

    let mc_dir = official_minecraft_dir();
    fs::create_dir_all(&mc_dir)
        .map_err(|e| format!("Erro ao acessar pasta .minecraft: {e}"))?;

    emit_progress(
        &app,
        "metadata",
        &format!(
            "Instalando perfil {} {} no Launcher Oficial...",
            instance.loader.display_name(),
            instance.mc_version
        ),
        50.0,
    );
    let version_id = install_loader_profile_into_official_mc(instance, &mc_dir).await?;

    emit_progress(
        &app,
        "profile",
        "Registrando instância isolada no Minecraft Oficial...",
        78.0,
    );
    let game_dir = storage::instance_dir(config, &instance.id);
    fs::create_dir_all(&game_dir)
        .map_err(|e| format!("Erro ao preparar pasta da instância: {e}"))?;

    upsert_official_profiles(
        &mc_dir,
        instance,
        &version_id,
        &game_dir,
        config.ram_mb,
        &config.jvm_args,
    )?;

    emit_progress(
        &app,
        "launch",
        "Abrindo Minecraft Launcher Oficial...",
        94.0,
    );
    open_official_minecraft_launcher()?;

    emit_progress(
        &app,
        "running",
        &format!(
            "Launcher Oficial aberto! Selecione 'VoidCraft • {}' e clique em Jogar.",
            instance.name
        ),
        100.0,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_profile_preserves_existing_keys_and_sets_gamedir() {
        let temp_dir =
            std::env::temp_dir().join(format!("voidcraft_mc_prof_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).unwrap();
        let prof_path = temp_dir.join("launcher_profiles.json");
        fs::write(
            &prof_path,
            r#"{"clientToken":"abc-123","profiles":{"existing":{"name":"Vanilla"}}}"#,
        )
        .unwrap();

        let inst = Instance {
            id: "pack-amigos".to_string(),
            name: "Pack Amigos".to_string(),
            mc_version: "1.21.4".to_string(),
            loader: ModLoader::Fabric,
            loader_version: Some("0.16.10".to_string()),
            ram_mb: Some(6144),
            auto_mods_enabled: true,
            created_at: "2026-12-18T00:00:00Z".to_string(),
            last_played: None,
        };
        let game_dir = temp_dir.join("instances").join("pack-amigos");

        upsert_profile_in_file(
            &prof_path,
            &inst,
            "fabric-loader-0.16.10-1.21.4",
            &game_dir,
            4096,
            "-XX:+UseG1GC",
        )
        .unwrap();

        let raw = fs::read_to_string(&prof_path).unwrap();
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["clientToken"], "abc-123");
        assert_eq!(parsed["profiles"]["existing"]["name"], "Vanilla");
        assert_eq!(
            parsed["profiles"]["voidcraft-pack-amigos"]["lastVersionId"],
            "fabric-loader-0.16.10-1.21.4"
        );
        assert_eq!(
            parsed["profiles"]["voidcraft-pack-amigos"]["gameDir"],
            game_dir.to_string_lossy().to_string()
        );
        assert_eq!(
            parsed["profiles"]["voidcraft-pack-amigos"]["javaArgs"],
            "-Xmx6144M -XX:+UseG1GC"
        );

        let _ = fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn legacy_config_defaults_to_official_launcher_mode() {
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
        assert_eq!(cfg.launch_mode, "official_launcher");
    }
}
