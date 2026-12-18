export type ModLoader = "vanilla" | "fabric" | "quilt" | "neoforge";

export interface AppConfig {
  azure_client_id: string;
  ram_mb: number;
  jvm_args: string;
  custom_java_path: string | null;
  ai_hub_dir: string;
  remote_manifest_url: string | null;
  selected_instance_id: string | null;
  data_dir: string;
  curseforge_api_key?: string | null;
  launch_mode?: "official_launcher" | "direct";
  minecraft_username?: string | null;
}

export interface MicrosoftAccount {
  uuid: string;
  username: string;
  access_token: string;
  refresh_token: string;
  xuid: string;
  expires_at: number;
  skin_url: string | null;
  owns_minecraft: boolean;
}

export interface Instance {
  id: string;
  name: string;
  mc_version: string;
  loader: ModLoader;
  loader_version: string | null;
  ram_mb: number | null;
  auto_mods_enabled: boolean;
  created_at: string;
  last_played: string | null;
}

export interface ModrinthModRule {
  slug: string;
  name: string;
  auto_install_on_new_version: boolean;
  auto_update: boolean;
  loaders: string[];
  pinned_version: string | null;
  notes: string | null;
}

export type CustomModSource = "LocalFile" | "DirectUrl" | "GithubRelease";

export interface CustomModRule {
  id: string;
  name: string;
  version: string;
  source_type: CustomModSource;
  local_path: string | null;
  download_url: string | null;
  github_repo: string | null;
  asset_pattern: string | null;
  sha256: string | null;
  game_versions: string[];
  loaders: string[];
  target_instances: string[];
  auto_install_on_new_version: boolean;
  auto_update: boolean;
  notes: string | null;
}

export interface AiManifest {
  schema_version: number;
  updated_at: string;
  remote_manifest_url: string | null;
  modrinth_mods: ModrinthModRule[];
  custom_mods: CustomModRule[];
}

export interface LaunchProgressEvent {
  stage: string;
  message: string;
  progress: number;
  detail: string | null;
}

export interface ModSyncResult {
  installed: string[];
  updated: string[];
  skipped: string[];
  unavailable: string[];
  errors: string[];
}

export interface DeviceCodeStartResponse {
  user_code: string;
  device_code: string;
  verification_uri: string;
  expires_in: number;
  interval: number;
  message: string;
}

export interface DeviceLoginPollResult {
  status: "pending" | "slow_down" | "authorized" | "expired" | "error";
  account: MicrosoftAccount | null;
  message: string | null;
}

export interface ModrinthSearchHit {
  project_id: string;
  slug: string;
  title: string;
  description: string;
  icon_url: string | null;
  downloads: number;
  author: string;
  categories: string[];
}

export interface InstanceModFileView {
  filename: string;
  size_bytes: number;
  source: string;
  name: string;
  version_number: string;
  slug_or_custom_id: string | null;
  auto_update: boolean;
}

export interface McVersionItem {
  id: string;
  version_type: string;
  release_time: string;
  url: string;
}

export interface LoaderVersionItem {
  version: string;
  stable: boolean;
}

export interface CreateInstanceRequest {
  name: string;
  mc_version: string;
  loader: ModLoader;
  loader_version: string | null;
  ram_mb: number | null;
  auto_mods_enabled: boolean;
}

export interface CreateInstanceResponse {
  instance: Instance;
  sync_result: ModSyncResult;
}

export interface OfficialNewsItem {
  id: string;
  title: string;
  version: string;
  release_type: string;
  date: string;
  short_text: string;
  image_url: string;
  content_path: string;
  read_more_url: string;
}

export interface PatchNoteDetail {
  title: string;
  version: string;
  body_html: string;
  image_url: string | null;
}

export type ModStoreSource = "all" | "modrinth" | "curseforge";

export interface StoreModItem {
  source: "modrinth" | "curseforge";
  id: string;
  slug: string;
  name: string;
  summary: string;
  icon_url: string | null;
  downloads: number;
  author: string;
  categories: string[];
  website_url: string;
}

export interface StoreModVersion {
  source: "modrinth" | "curseforge";
  version_id: string;
  name: string;
  version_number: string;
  release_type: string;
  game_versions: string[];
  loaders: string[];
  filename: string;
  download_url: string | null;
  file_size: number;
  sha512: string | null;
  date_published: string;
}

export interface InstallStoreModRequest {
  source: "modrinth" | "curseforge";
  instance_id: string;
  mod_id: string;
  slug: string;
  mod_name: string;
  version_id: string | null;
}

export interface InstallStoreModResponse {
  mod_name: string;
  filename: string;
  version_number: string;
  source: string;
  dependencies_installed: string[];
}

export interface FriendEntry {
  id: string;
  username: string;
  note: string | null;
  added_at: string;
}

export interface CosmeticsProfile {
  enabled: boolean;
  cape: string;
  wings: string;
  hat: string;
  aura_color: string;
  custom_cape_url: string | null;
  updated_at: string;
}

export interface SkinTextureResult {
  data_url: string;
  slim: boolean;
  username: string | null;
  uuid: string | null;
}
