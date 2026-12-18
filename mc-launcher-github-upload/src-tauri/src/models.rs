use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ModLoader {
    Vanilla,
    Fabric,
    Quilt,
    #[serde(alias = "neoforge")]
    NeoForge,
}

impl ModLoader {
    pub fn as_str(&self) -> &'static str {
        match self {
            ModLoader::Vanilla => "vanilla",
            ModLoader::Fabric => "fabric",
            ModLoader::Quilt => "quilt",
            ModLoader::NeoForge => "neoforge",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            ModLoader::Vanilla => "Vanilla",
            ModLoader::Fabric => "Fabric",
            ModLoader::Quilt => "Quilt",
            ModLoader::NeoForge => "NeoForge",
        }
    }
}

fn default_launch_mode() -> String {
    "official_launcher".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub azure_client_id: String,
    pub ram_mb: u32,
    pub jvm_args: String,
    pub custom_java_path: Option<String>,
    pub ai_hub_dir: String,
    pub remote_manifest_url: Option<String>,
    pub selected_instance_id: Option<String>,
    pub data_dir: String,
    #[serde(default)]
    pub curseforge_api_key: Option<String>,
    #[serde(default = "default_launch_mode")]
    pub launch_mode: String,
    #[serde(default)]
    pub minecraft_username: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicrosoftAccount {
    pub uuid: String,
    pub username: String,
    pub access_token: String,
    pub refresh_token: String,
    pub xuid: String,
    pub expires_at: i64,
    pub skin_url: Option<String>,
    pub owns_minecraft: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: ModLoader,
    pub loader_version: Option<String>,
    pub ram_mb: Option<u32>,
    pub auto_mods_enabled: bool,
    pub created_at: String,
    pub last_played: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthModRule {
    pub slug: String,
    pub name: String,
    pub auto_install_on_new_version: bool,
    pub auto_update: bool,
    #[serde(default)]
    pub loaders: Vec<String>,
    pub pinned_version: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum CustomModSource {
    LocalFile,
    DirectUrl,
    GithubRelease,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomModRule {
    pub id: String,
    pub name: String,
    pub version: String,
    pub source_type: CustomModSource,
    pub local_path: Option<String>,
    pub download_url: Option<String>,
    pub github_repo: Option<String>,
    pub asset_pattern: Option<String>,
    pub sha256: Option<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub target_instances: Vec<String>,
    pub auto_install_on_new_version: bool,
    pub auto_update: bool,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiManifest {
    pub schema_version: u32,
    pub updated_at: String,
    pub remote_manifest_url: Option<String>,
    #[serde(default)]
    pub modrinth_mods: Vec<ModrinthModRule>,
    #[serde(default)]
    pub custom_mods: Vec<CustomModRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledModRecord {
    pub id: String,
    pub name: String,
    pub source: String, // "modrinth" | "custom"
    pub slug_or_custom_id: String,
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    pub version_number: String,
    pub filename: String,
    pub sha512: Option<String>,
    pub sha256: Option<String>,
    pub auto_update: bool,
    pub installed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InstanceLockfile {
    pub mods: Vec<InstalledModRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchProgressEvent {
    pub stage: String,
    pub message: String,
    pub progress: f32,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModSyncResult {
    pub installed: Vec<String>,
    pub updated: Vec<String>,
    pub skipped: Vec<String>,
    pub unavailable: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCodeStartResponse {
    pub user_code: String,
    pub device_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthSearchHit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub author: String,
    pub categories: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceModFileView {
    pub filename: String,
    pub size_bytes: u64,
    pub source: String,
    pub name: String,
    pub version_number: String,
    pub slug_or_custom_id: Option<String>,
    pub auto_update: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McVersionItem {
    pub id: String,
    pub version_type: String,
    pub release_time: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateInstanceRequest {
    pub name: String,
    pub mc_version: String,
    pub loader: ModLoader,
    pub loader_version: Option<String>,
    pub ram_mb: Option<u32>,
    pub auto_mods_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateInstanceResponse {
    pub instance: Instance,
    pub sync_result: ModSyncResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfficialNewsItem {
    pub id: String,
    pub title: String,
    pub version: String,
    pub release_type: String,
    pub date: String,
    pub short_text: String,
    pub image_url: String,
    pub content_path: String,
    pub read_more_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchNoteDetail {
    pub title: String,
    pub version: String,
    pub body_html: String,
    pub image_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreModItem {
    pub source: String, // "modrinth" | "curseforge"
    pub id: String,
    pub slug: String,
    pub name: String,
    pub summary: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub author: String,
    pub categories: Vec<String>,
    pub website_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreModVersion {
    pub source: String,
    pub version_id: String,
    pub name: String,
    pub version_number: String,
    pub release_type: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub filename: String,
    pub download_url: Option<String>,
    pub file_size: u64,
    pub sha512: Option<String>,
    pub date_published: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallStoreModRequest {
    pub source: String, // "modrinth" | "curseforge"
    pub instance_id: String,
    pub mod_id: String,
    pub slug: String,
    pub mod_name: String,
    pub version_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallStoreModResponse {
    pub mod_name: String,
    pub filename: String,
    pub version_number: String,
    pub source: String,
    pub dependencies_installed: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FriendEntry {
    pub id: String,
    pub username: String,
    pub note: Option<String>,
    pub added_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CosmeticsProfile {
    pub enabled: bool,
    pub cape: String,
    pub wings: String,
    pub hat: String,
    pub aura_color: String,
    pub custom_cape_url: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinTextureResult {
    pub data_url: String,
    pub slim: bool,
    pub username: Option<String>,
    pub uuid: Option<String>,
}
