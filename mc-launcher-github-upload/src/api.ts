import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import type {
  AiManifest,
  AppConfig,
  CosmeticsProfile,
  CreateInstanceRequest,
  CreateInstanceResponse,
  DeviceCodeStartResponse,
  DeviceLoginPollResult,
  FriendEntry,
  InstallStoreModRequest,
  InstallStoreModResponse,
  Instance,
  InstanceModFileView,
  LaunchProgressEvent,
  LoaderVersionItem,
  McVersionItem,
  MicrosoftAccount,
  ModLoader,
  ModSyncResult,
  ModrinthSearchHit,
  OfficialNewsItem,
  PatchNoteDetail,
  SkinTextureResult,
  StoreModItem,
  StoreModVersion,
} from "./types";

export const api = {
  getConfig: () => invoke<AppConfig>("get_config"),
  saveConfig: (config: AppConfig) => invoke<AppConfig>("save_config_cmd", { config }),
  openPath: (path: string) => invoke<void>("open_path_in_explorer", { path }),
  openAiHubFolder: () => invoke<void>("open_ai_hub_folder"),
  openInstanceFolder: (instanceId: string) =>
    invoke<void>("open_instance_folder", { instanceId }),

  getAccount: () => invoke<MicrosoftAccount | null>("get_account"),
  loginMicrosoftWeb: () => invoke<MicrosoftAccount>("login_microsoft_web_cmd"),
  cancelMicrosoftLogin: () => invoke<void>("cancel_microsoft_login_cmd"),
  startMicrosoftLogin: (clientId: string) =>
    invoke<DeviceCodeStartResponse>("start_microsoft_login", { clientId }),
  pollMicrosoftLogin: (clientId: string, deviceCode: string) =>
    invoke<DeviceLoginPollResult>("poll_microsoft_login", { clientId, deviceCode }),
  refreshAccount: () => invoke<MicrosoftAccount>("refresh_account_cmd"),
  logoutAccount: () => invoke<void>("logout_account_cmd"),

  fetchMcVersions: () => invoke<McVersionItem[]>("fetch_mc_versions_cmd"),
  fetchLoaderVersions: (loader: ModLoader, mcVersion: string) =>
    invoke<LoaderVersionItem[]>("fetch_loader_versions_cmd", { loader, mcVersion }),

  listInstances: () => invoke<Instance[]>("list_instances_cmd"),
  selectInstance: (instanceId: string) =>
    invoke<void>("select_instance_cmd", { instanceId }),
  createInstanceWithAutomods: (req: CreateInstanceRequest) =>
    invoke<CreateInstanceResponse>("create_instance_with_automods", { req }),
  deleteInstance: (instanceId: string) =>
    invoke<void>("delete_instance_cmd", { instanceId }),

  getAiManifest: () => invoke<AiManifest>("get_ai_manifest_cmd"),
  saveAiManifest: (manifest: AiManifest) =>
    invoke<AiManifest>("save_ai_manifest_cmd", { manifest }),
  searchModrinth: (
    query: string,
    loader?: string,
    gameVersion?: string,
    limit = 12
  ) =>
    invoke<ModrinthSearchHit[]>("search_modrinth_cmd", {
      query,
      loader: loader ?? null,
      gameVersion: gameVersion ?? null,
      limit,
    }),

  syncInstanceMods: (instanceId: string) =>
    invoke<ModSyncResult>("sync_instance_mods_cmd", { instanceId }),
  listInstanceMods: (instanceId: string) =>
    invoke<InstanceModFileView[]>("list_instance_mods_cmd", { instanceId }),
  toggleInstanceModAutoUpdate: (
    instanceId: string,
    slugOrId: string,
    autoUpdate: boolean
  ) =>
    invoke<void>("toggle_instance_mod_auto_update", {
      instanceId,
      slugOrId,
      autoUpdate,
    }),
  deleteInstanceMod: (instanceId: string, filename: string) =>
    invoke<void>("delete_instance_mod_cmd", { instanceId, filename }),

  launchInstance: (instanceId: string) =>
    invoke<void>("launch_instance_cmd", { instanceId }),
  openOfficialLauncher: () => invoke<void>("open_official_launcher_cmd"),

  fetchOfficialNews: (limit = 12) =>
    invoke<OfficialNewsItem[]>("fetch_official_news_cmd", { limit }),
  fetchPatchNoteDetail: (contentPath: string) =>
    invoke<PatchNoteDetail>("fetch_patch_note_detail_cmd", { contentPath }),

  searchModStore: (
    source: string,
    query: string,
    loader?: string,
    gameVersion?: string,
    sort = "downloads",
    limit = 14
  ) =>
    invoke<StoreModItem[]>("search_mod_store_cmd", {
      source,
      query,
      loader: loader ?? null,
      gameVersion: gameVersion ?? null,
      sort,
      limit,
    }),
  fetchModVersions: (
    source: string,
    modId: string,
    loader?: string,
    gameVersion?: string
  ) =>
    invoke<StoreModVersion[]>("fetch_mod_versions_cmd", {
      source,
      modId,
      loader: loader ?? null,
      gameVersion: gameVersion ?? null,
    }),
  installStoreMod: (req: InstallStoreModRequest) =>
    invoke<InstallStoreModResponse>("install_store_mod_cmd", { req }),

  listFriends: () => invoke<FriendEntry[]>("list_friends_cmd"),
  addFriend: (username: string, note?: string) =>
    invoke<FriendEntry[]>("add_friend_cmd", { username, note: note ?? null }),
  removeFriend: (id: string) => invoke<FriendEntry[]>("remove_friend_cmd", { id }),

  getCosmetics: () => invoke<CosmeticsProfile>("get_cosmetics_cmd"),
  saveCosmetics: (profile: CosmeticsProfile) =>
    invoke<CosmeticsProfile>("save_cosmetics_cmd", { profile }),

  fetchMinecraftSkin: (
    usernameOrUuid?: string | null,
    directSkinUrl?: string | null
  ) =>
    invoke<SkinTextureResult>("fetch_minecraft_skin_cmd", {
      usernameOrUuid: usernameOrUuid ?? null,
      directSkinUrl: directSkinUrl ?? null,
    }),
};

export function onLaunchProgress(
  cb: (ev: LaunchProgressEvent) => void
): Promise<UnlistenFn> {
  return listen<LaunchProgressEvent>("launch-progress", (e) => cb(e.payload));
}

export function onGameLog(cb: (line: string) => void): Promise<UnlistenFn> {
  return listen<string>("game-log", (e) => cb(e.payload));
}

export function onGameExited(cb: (code: number) => void): Promise<UnlistenFn> {
  return listen<number>("game-exited", (e) => cb(e.payload));
}
