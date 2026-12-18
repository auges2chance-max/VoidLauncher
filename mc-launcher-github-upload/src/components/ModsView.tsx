import { useEffect, useState } from "react";
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  Bot,
  Check,
  Copy,
  Download,
  ExternalLink,
  FolderOpen,
  Layers,
  ListFilter,
  Plus,
  RefreshCw,
  Search,
  Sparkles,
  Store,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../api";
import type {
  AiManifest,
  AppConfig,
  CustomModRule,
  CustomModSource,
  Instance,
  InstanceModFileView,
  ModStoreSource,
  ModSyncResult,
  ModrinthModRule,
  ModrinthSearchHit,
  StoreModItem,
  StoreModVersion,
} from "../types";

interface ModsViewProps {
  config: AppConfig;
  instances: Instance[];
  selectedInstance: Instance | null;
  manifest: AiManifest;
  onSelectInstance: (id: string) => void;
  onManifestSaved: (next: AiManifest) => void;
  onSyncCompleted: (res: ModSyncResult) => void;
}

type ModsSubTab = "store" | "blueprint" | "ai-hub" | "installed";

function formatDownloads(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(0)}K`;
  return String(n);
}

function formatBytes(bytes: number): string {
  if (!bytes) return "";
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

export function ModsView({
  config,
  instances,
  selectedInstance,
  manifest,
  onSelectInstance,
  onManifestSaved,
  onSyncCompleted,
}: ModsViewProps) {
  const [subTab, setSubTab] = useState<ModsSubTab>("store");

  // Unified Mod Store (Modrinth + CurseForge)
  const [storeSource, setStoreSource] = useState<ModStoreSource>("all");
  const [storeQuery, setStoreQuery] = useState("");
  const [storeSort, setStoreSort] = useState("downloads");
  const [storeResults, setStoreResults] = useState<StoreModItem[]>([]);
  const [storeLoading, setStoreLoading] = useState(false);
  const [installingKey, setInstallingKey] = useState<string | null>(null);

  // Version Picker Modal
  const [pickerMod, setPickerMod] = useState<StoreModItem | null>(null);
  const [pickerVersions, setPickerVersions] = useState<StoreModVersion[]>([]);
  const [pickerLoading, setPickerLoading] = useState(false);
  const [pickerFilterAll, setPickerFilterAll] = useState(false);

  // Modrinth Blueprint search
  const [searchQuery, setSearchQuery] = useState("");
  const [searchHits, setSearchHits] = useState<ModrinthSearchHit[]>([]);
  const [searching, setSearching] = useState(false);

  // Installed mods
  const [installedMods, setInstalledMods] = useState<InstanceModFileView[]>([]);
  const [syncing, setSyncing] = useState(false);
  const [copiedPrompt, setCopiedPrompt] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  // Custom mod modal
  const [customModalOpen, setCustomModalOpen] = useState(false);
  const [cName, setCName] = useState("");
  const [cVersion, setCVersion] = useState("1.0.0");
  const [cSourceType, setCSourceType] = useState<CustomModSource>("LocalFile");
  const [cLocalPath, setCLocalPath] = useState("custom-jars/");
  const [cDownloadUrl, setCDownloadUrl] = useState("");
  const [cGithubRepo, setCGithubRepo] = useState("");
  const [cAssetPattern, setCAssetPattern] = useState(".jar");
  const [cGameVersions, setCGameVersions] = useState("*");
  const [cLoaders, setCLoaders] = useState("fabric");

  async function refreshInstalled() {
    if (!selectedInstance) return;
    try {
      const list = await api.listInstanceMods(selectedInstance.id);
      setInstalledMods(list);
    } catch {
      setInstalledMods([]);
    }
  }

  useEffect(() => {
    refreshInstalled();
  }, [selectedInstance?.id, subTab]);

  async function loadStore(overrideQuery?: string) {
    setStoreLoading(true);
    setStatusMsg(null);
    try {
      const loader =
        selectedInstance && selectedInstance.loader !== "vanilla"
          ? selectedInstance.loader
          : undefined;
      const gv = selectedInstance?.mc_version;
      const results = await api.searchModStore(
        storeSource,
        overrideQuery !== undefined ? overrideQuery : storeQuery,
        loader,
        gv,
        storeSort,
        16
      );
      setStoreResults(results);
    } catch (err) {
      setStatusMsg(String(err));
    } finally {
      setStoreLoading(false);
    }
  }

  useEffect(() => {
    if (subTab === "store") {
      loadStore();
    }
  }, [subTab, storeSource, storeSort, selectedInstance?.id]);

  function isModInstalled(item: StoreModItem): boolean {
    const key =
      item.source === "curseforge" ? `cf:${item.id}` : item.slug;
    return installedMods.some(
      (m) =>
        m.slug_or_custom_id === key ||
        m.slug_or_custom_id === item.id ||
        m.name.toLowerCase() === item.name.toLowerCase()
    );
  }

  async function handleDirectInstall(
    item: StoreModItem,
    versionId: string | null = null
  ) {
    if (!selectedInstance) return;
    const lockKey = `${item.source}:${item.id}:${versionId ?? "auto"}`;
    setInstallingKey(lockKey);
    setStatusMsg(null);
    try {
      const res = await api.installStoreMod({
        source: item.source,
        instance_id: selectedInstance.id,
        mod_id: item.id,
        slug: item.slug,
        mod_name: item.name,
        version_id: versionId,
      });
      await refreshInstalled();
      const depTxt =
        res.dependencies_installed.length > 0
          ? ` (+ ${res.dependencies_installed.length} dependência(s))`
          : "";
      setStatusMsg(
        `Instalado '${res.mod_name}' (${res.version_number}) em ${selectedInstance.name}${depTxt}!`
      );
      if (pickerMod) setPickerMod(null);
    } catch (err) {
      setStatusMsg(String(err));
    } finally {
      setInstallingKey(null);
    }
  }

  async function openVersionPicker(item: StoreModItem, ignoreFilter = false) {
    setPickerMod(item);
    setPickerVersions([]);
    setPickerLoading(true);
    setPickerFilterAll(ignoreFilter);
    try {
      const loader =
        !ignoreFilter && selectedInstance && selectedInstance.loader !== "vanilla"
          ? selectedInstance.loader
          : undefined;
      const gv = !ignoreFilter ? selectedInstance?.mc_version : undefined;
      const vers = await api.fetchModVersions(item.source, item.id, loader, gv);
      setPickerVersions(vers);
    } catch (err) {
      setStatusMsg(String(err));
    } finally {
      setPickerLoading(false);
    }
  }

  async function addStoreModToBlueprint(item: StoreModItem) {
    if (item.source !== "modrinth") return;
    if (manifest.modrinth_mods.some((m) => m.slug === item.slug)) {
      setStatusMsg(`'${item.name}' já está na lista Auto-Mod.`);
      return;
    }
    const nextRule: ModrinthModRule = {
      slug: item.slug,
      name: item.name,
      auto_install_on_new_version: true,
      auto_update: true,
      loaders: [],
      pinned_version: null,
      notes: `Adicionado via Loja Modrinth (${item.author})`,
    };
    const saved = await api.saveAiManifest({
      ...manifest,
      modrinth_mods: [...manifest.modrinth_mods, nextRule],
    });
    onManifestSaved(saved);
    setStatusMsg(`'${item.name}' adicionado ao Auto-Mod Blueprint!`);
  }

  async function handleSearchModrinth(e: React.FormEvent) {
    e.preventDefault();
    if (!searchQuery.trim()) return;
    setSearching(true);
    try {
      const hits = await api.searchModrinth(
        searchQuery,
        selectedInstance?.loader !== "vanilla" ? selectedInstance?.loader : undefined,
        selectedInstance?.mc_version
      );
      setSearchHits(hits);
    } catch (err) {
      setStatusMsg(String(err));
    } finally {
      setSearching(false);
    }
  }

  async function addModrinthRule(hit: ModrinthSearchHit) {
    if (manifest.modrinth_mods.some((m) => m.slug === hit.slug)) {
      setStatusMsg(`'${hit.title}' já está na lista Auto-Mod.`);
      return;
    }
    const nextRule: ModrinthModRule = {
      slug: hit.slug,
      name: hit.title,
      auto_install_on_new_version: true,
      auto_update: true,
      loaders: [],
      pinned_version: null,
      notes: `Adicionado via busca Modrinth (${hit.author})`,
    };
    const updated: AiManifest = {
      ...manifest,
      modrinth_mods: [...manifest.modrinth_mods, nextRule],
    };
    const saved = await api.saveAiManifest(updated);
    onManifestSaved(saved);
    setStatusMsg(`'${hit.title}' adicionado ao Auto-Mod!`);
  }

  async function toggleBlueprintField(
    slug: string,
    field: "auto_install_on_new_version" | "auto_update"
  ) {
    const updated: AiManifest = {
      ...manifest,
      modrinth_mods: manifest.modrinth_mods.map((m) =>
        m.slug === slug ? { ...m, [field]: !m[field] } : m
      ),
    };
    const saved = await api.saveAiManifest(updated);
    onManifestSaved(saved);
  }

  async function removeModrinthRule(slug: string) {
    const updated: AiManifest = {
      ...manifest,
      modrinth_mods: manifest.modrinth_mods.filter((m) => m.slug !== slug),
    };
    const saved = await api.saveAiManifest(updated);
    onManifestSaved(saved);
  }

  async function handleAddCustomMod(e: React.FormEvent) {
    e.preventDefault();
    const id =
      cName
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, "-")
        .replace(/^-|-$/g, "") || `custom-${Date.now()}`;

    const rule: CustomModRule = {
      id,
      name: cName.trim(),
      version: cVersion.trim() || "1.0.0",
      source_type: cSourceType,
      local_path: cSourceType === "LocalFile" ? cLocalPath.trim() : null,
      download_url: cSourceType === "DirectUrl" ? cDownloadUrl.trim() : null,
      github_repo: cSourceType === "GithubRelease" ? cGithubRepo.trim() : null,
      asset_pattern:
        cSourceType === "GithubRelease" ? cAssetPattern.trim() || ".jar" : null,
      sha256: null,
      game_versions: cGameVersions
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean),
      loaders: cLoaders
        .split(",")
        .map((s) => s.trim().toLowerCase())
        .filter(Boolean),
      target_instances: [],
      auto_install_on_new_version: true,
      auto_update: true,
      notes: "Mod customizado gerenciado pelo AI Mod Hub",
    };

    const nextList = [
      ...manifest.custom_mods.filter((c) => c.id !== rule.id),
      rule,
    ];
    const saved = await api.saveAiManifest({
      ...manifest,
      custom_mods: nextList,
    });
    onManifestSaved(saved);
    setCustomModalOpen(false);
    setCName("");
    setStatusMsg(`Mod customizado '${rule.name}' salvo no AI Mod Hub!`);
  }

  async function toggleCustomAutoUpdate(id: string) {
    const saved = await api.saveAiManifest({
      ...manifest,
      custom_mods: manifest.custom_mods.map((c) =>
        c.id === id ? { ...c, auto_update: !c.auto_update } : c
      ),
    });
    onManifestSaved(saved);
  }

  async function removeCustomMod(id: string) {
    const saved = await api.saveAiManifest({
      ...manifest,
      custom_mods: manifest.custom_mods.filter((c) => c.id !== id),
    });
    onManifestSaved(saved);
  }

  async function handlePickJar() {
    const picked = await openFileDialog({
      multiple: false,
      filters: [{ name: "Minecraft Mod JAR", extensions: ["jar"] }],
    });
    if (typeof picked === "string") {
      setCLocalPath(picked);
      if (!cName.trim()) {
        const base =
          picked.split(/[\\/]/).pop()?.replace(/\.jar$/i, "") ?? "Meu Mod";
        setCName(base);
      }
    }
  }

  async function handleReloadAndSync() {
    if (!selectedInstance) return;
    setSyncing(true);
    setStatusMsg(null);
    try {
      const freshManifest = await api.getAiManifest();
      onManifestSaved(freshManifest);
      const res = await api.syncInstanceMods(selectedInstance.id);
      onSyncCompleted(res);
      await refreshInstalled();
      setStatusMsg(
        `Sync concluído: ${res.installed.length} instalados, ${res.updated.length} atualizados, ${res.skipped.length} ignorados.`
      );
    } catch (err) {
      setStatusMsg(String(err));
    } finally {
      setSyncing(false);
    }
  }

  async function handleCopyAiPrompt() {
    const prompt = `Você está conectado ao AI Mod Hub do meu VoidCraft Launcher.\nPasta do Hub: ${config.ai_hub_dir}\nArquivo de Manifesto: ${config.ai_hub_dir}\\automod-manifest.json\nPasta de JARs customizados: ${config.ai_hub_dir}\\custom-jars\n\nSempre que eu pedir para atualizar ou adicionar um mod customizado/fora do Modrinth, leia o AI_INSTRUCTIONS.md dessa pasta, atualize o arquivo .jar (ou local_path/download_url/github_repo) e atualize a entrada em "custom_mods" no automod-manifest.json incrementando "version".`;
    await navigator.clipboard.writeText(prompt);
    setCopiedPrompt(true);
    setTimeout(() => setCopiedPrompt(false), 2500);
  }

  return (
    <div className="panel-view">
      <div className="panel-container">
        <div className="glass-card">
          <div className="glass-card-header">
            <div>
              <h2 className="section-title">
                <Store size={15} color="#c084fc" /> Central de Mods (Modrinth, CurseForge & AI Hub)
              </h2>
              <p className="section-sub">
                Baixe mods direto do Modrinth ou CurseForge para a pasta da sua versão sem abrir o navegador, ou gerencie seu Auto-Mod e AI Hub.
              </p>
            </div>
            <button
              type="button"
              className="btn btn-primary"
              onClick={handleReloadAndSync}
              disabled={syncing || !selectedInstance}
            >
              <RefreshCw size={13} className={syncing ? "spin" : ""} />
              {syncing ? "Sincronizando..." : "Recarregar & Sincronizar"}
            </button>
          </div>

          <div className="subtabs">
            <button
              type="button"
              className={`subtab ${subTab === "store" ? "active" : ""}`}
              onClick={() => setSubTab("store")}
            >
              Explorar & Baixar (Modrinth + CurseForge)
            </button>
            <button
              type="button"
              className={`subtab ${subTab === "blueprint" ? "active" : ""}`}
              onClick={() => setSubTab("blueprint")}
            >
              Auto-Mod (Blueprint)
            </button>
            <button
              type="button"
              className={`subtab ${subTab === "ai-hub" ? "active" : ""}`}
              onClick={() => setSubTab("ai-hub")}
            >
              AI Mod Hub (Custom)
            </button>
            <button
              type="button"
              className={`subtab ${subTab === "installed" ? "active" : ""}`}
              onClick={() => setSubTab("installed")}
            >
              Instalados ({installedMods.length})
            </button>
          </div>

          {statusMsg && (
            <div
              style={{
                marginTop: "10px",
                fontSize: "11px",
                color: "#e9d5ff",
                background: "rgba(168, 85, 247, 0.12)",
                border: "1px solid rgba(192, 132, 252, 0.35)",
                padding: "8px 11px",
                borderRadius: "4px",
              }}
            >
              {statusMsg}
            </div>
          )}
        </div>

        {/* SUBTAB 1: DIRECT MODRINTH + CURSEFORGE BROWSER */}
        {subTab === "store" && (
          <div className="glass-card">
            {/* Target Instance & Filters */}
            <div className="store-controls-bar">
              <div style={{ display: "flex", alignItems: "center", gap: "8px", flexWrap: "wrap" }}>
                <span style={{ fontSize: "11px", color: "var(--text-muted)", display: "flex", alignItems: "center", gap: "5px" }}>
                  <Layers size={13} color="#c084fc" /> Instalar em:
                </span>
                <select
                  className="select"
                  style={{ width: "auto", minWidth: "220px", padding: "6px 10px" }}
                  value={selectedInstance?.id ?? ""}
                  onChange={(e) => onSelectInstance(e.target.value)}
                >
                  {instances.map((inst) => (
                    <option key={inst.id} value={inst.id}>
                      {inst.name} ({inst.mc_version} • {inst.loader})
                    </option>
                  ))}
                </select>
              </div>

              <div style={{ display: "flex", alignItems: "center", gap: "6px", flexWrap: "wrap" }}>
                {(["all", "modrinth", "curseforge"] as ModStoreSource[]).map((src) => (
                  <button
                    key={src}
                    type="button"
                    className={`source-pill ${storeSource === src ? "active" : ""} ${src}`}
                    onClick={() => setStoreSource(src)}
                  >
                    {src === "all"
                      ? "Todos"
                      : src === "modrinth"
                      ? "Modrinth"
                      : "CurseForge"}
                  </button>
                ))}

                <select
                  className="select"
                  style={{ width: "auto", padding: "6px 10px" }}
                  value={storeSort}
                  onChange={(e) => setStoreSort(e.target.value)}
                >
                  <option value="downloads">Mais Baixados</option>
                  <option value="relevance">Relevância</option>
                  <option value="updated">Mais Recentes</option>
                </select>
              </div>
            </div>

            <form
              onSubmit={(e) => {
                e.preventDefault();
                loadStore();
              }}
              style={{ display: "flex", gap: "8px", marginTop: "12px", marginBottom: "14px" }}
            >
              <input
                className="input"
                value={storeQuery}
                onChange={(e) => setStoreQuery(e.target.value)}
                placeholder={`Buscar mods para ${selectedInstance?.mc_version ?? "Minecraft"} (${selectedInstance?.loader ?? "fabric"}) no Modrinth e CurseForge...`}
              />
              <button type="submit" className="btn btn-primary" disabled={storeLoading}>
                <Search size={13} />
                {storeLoading ? "Buscando..." : "Buscar"}
              </button>
            </form>

            {selectedInstance?.loader === "vanilla" && (
              <div
                style={{
                  marginBottom: "12px",
                  padding: "9px 12px",
                  borderRadius: "4px",
                  border: "1px solid rgba(251, 191, 36, 0.35)",
                  background: "rgba(251, 191, 36, 0.08)",
                  fontSize: "11px",
                  color: "#fde68a",
                }}
              >
                A instância selecionada é <strong>Vanilla</strong>. Escolha ou crie uma instância <strong>Fabric</strong> ou <strong>Quilt</strong> acima para instalar mods.
              </div>
            )}

            {storeLoading && storeResults.length === 0 ? (
              <div style={{ fontSize: "12px", color: "var(--text-muted)", padding: "18px 0" }}>
                Conectando ao Modrinth e CurseForge...
              </div>
            ) : storeResults.length === 0 ? (
              <div style={{ fontSize: "12px", color: "var(--text-muted)", padding: "18px 0" }}>
                Nenhum mod encontrado para essa busca e versão.
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: "8px" }}>
                {storeResults.map((item) => {
                  const installed = isModInstalled(item);
                  const isBusy = installingKey === `${item.source}:${item.id}:auto`;

                  return (
                    <div key={`${item.source}-${item.id}`} className="row-item">
                      <div style={{ display: "flex", alignItems: "center", gap: "12px", minWidth: 0, flex: 1 }}>
                        {item.icon_url ? (
                          <img
                            src={item.icon_url}
                            alt=""
                            style={{
                              width: 40,
                              height: 40,
                              borderRadius: 6,
                              objectFit: "cover",
                              border: "1px solid var(--border-subtle)",
                              flexShrink: 0,
                            }}
                          />
                        ) : (
                          <div
                            style={{
                              width: 40,
                              height: 40,
                              borderRadius: 6,
                              background: "rgba(255,255,255,0.06)",
                              flexShrink: 0,
                            }}
                          />
                        )}

                        <div style={{ minWidth: 0 }}>
                          <div style={{ display: "flex", alignItems: "center", gap: "8px", flexWrap: "wrap" }}>
                            <span style={{ fontSize: "13px", fontWeight: 600 }}>
                              {item.name}
                            </span>
                            <span
                              className={`badge ${
                                item.source === "modrinth" ? "green" : "amber"
                              }`}
                            >
                              {item.source === "modrinth" ? "Modrinth" : "CurseForge"}
                            </span>
                            <span className="badge lavender">
                              {formatDownloads(item.downloads)} downloads
                            </span>
                            <span style={{ fontSize: "10.5px", color: "var(--text-muted)" }}>
                              por {item.author}
                            </span>
                          </div>
                          <div
                            style={{
                              fontSize: "11px",
                              color: "var(--text-muted)",
                              marginTop: "4px",
                              overflow: "hidden",
                              textOverflow: "ellipsis",
                              whiteSpace: "nowrap",
                              maxWidth: "560px",
                            }}
                          >
                            {item.summary}
                          </div>
                        </div>
                      </div>

                      <div style={{ display: "flex", alignItems: "center", gap: "7px", flexShrink: 0 }}>
                        <button
                          type="button"
                          className={`btn btn-sm ${installed ? "" : "btn-primary"}`}
                          disabled={
                            isBusy ||
                            !selectedInstance ||
                            selectedInstance.loader === "vanilla"
                          }
                          onClick={() => handleDirectInstall(item, null)}
                        >
                          {isBusy ? (
                            <RefreshCw size={12} className="spin" />
                          ) : installed ? (
                            <Check size={12} color="#4ade80" />
                          ) : (
                            <Download size={12} />
                          )}
                          {isBusy ? "Baixando..." : installed ? "Instalado" : "Baixar"}
                        </button>

                        <button
                          type="button"
                          className="btn btn-sm"
                          title="Escolher versão específica deste mod"
                          onClick={() => openVersionPicker(item, false)}
                        >
                          <ListFilter size={12} /> Versões
                        </button>

                        {item.source === "modrinth" && (
                          <button
                            type="button"
                            className="btn btn-sm"
                            title="Adicionar ao Auto-Mod Blueprint"
                            onClick={() => addStoreModToBlueprint(item)}
                          >
                            <Plus size={12} /> Auto-Mod
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        )}

        {/* SUBTAB 2: MODRINTH BLUEPRINT */}
        {subTab === "blueprint" && (
          <>
            <div className="glass-card">
              <div className="glass-card-header">
                <div>
                  <h3 className="section-title">Adicionar Mod do Modrinth ao Auto-Mod</h3>
                  <p className="section-sub">
                    Mods adicionados aqui serão baixados automaticamente ao criar uma nova versão e atualizados antes de abrir o jogo.
                  </p>
                </div>
              </div>
              <form
                onSubmit={handleSearchModrinth}
                style={{ display: "flex", gap: "8px" }}
              >
                <input
                  className="input"
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  placeholder="Buscar no Modrinth (ex: sodium, jei, essential, voicechat)..."
                />
                <button type="submit" className="btn btn-primary" disabled={searching}>
                  <Search size={13} />
                  {searching ? "Buscando..." : "Buscar"}
                </button>
              </form>

              {searchHits.length > 0 && (
                <div style={{ marginTop: "12px", maxHeight: "230px", overflowY: "auto" }}>
                  {searchHits.map((hit) => (
                    <div key={hit.project_id} className="row-item">
                      <div style={{ display: "flex", alignItems: "center", gap: "10px", minWidth: 0 }}>
                        {hit.icon_url && (
                          <img
                            src={hit.icon_url}
                            alt=""
                            style={{ width: 28, height: 28, borderRadius: 4, objectFit: "cover" }}
                          />
                        )}
                        <div style={{ minWidth: 0 }}>
                          <div style={{ fontSize: "12px", fontWeight: 600, display: "flex", alignItems: "center", gap: "8px" }}>
                            <span>{hit.title}</span>
                            <span style={{ color: "var(--text-muted)", fontWeight: 400 }}>
                              ({hit.slug})
                            </span>
                            <span className="badge lavender">
                              {formatDownloads(hit.downloads)} downloads
                            </span>
                          </div>
                          <div
                            style={{
                              fontSize: "10.5px",
                              color: "var(--text-muted)",
                              whiteSpace: "nowrap",
                              overflow: "hidden",
                              textOverflow: "ellipsis",
                              maxWidth: "560px",
                            }}
                          >
                            {hit.description}
                          </div>
                        </div>
                      </div>
                      <button
                        type="button"
                        className="btn btn-sm btn-primary"
                        onClick={() => addModrinthRule(hit)}
                      >
                        <Plus size={12} /> Adicionar
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="glass-card">
              <div className="glass-card-header">
                <div>
                  <h3 className="section-title">
                    Regras de Auto-Mod & Exclusões ({manifest.modrinth_mods.length})
                  </h3>
                  <p className="section-sub">
                    Desative as chaves em mods como o <strong>Essential</strong> para impedir o download automático em novas versões e o auto-update.
                  </p>
                </div>
              </div>

              {manifest.modrinth_mods.map((rule) => (
                <div key={rule.slug} className="row-item">
                  <div>
                    <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                      <span style={{ fontSize: "12.5px", fontWeight: 600 }}>{rule.name}</span>
                      <span className="badge">{rule.slug}</span>
                      {!rule.auto_install_on_new_version && !rule.auto_update && (
                        <span className="badge amber">Excluído</span>
                      )}
                    </div>
                    {rule.notes && (
                      <div style={{ fontSize: "10.5px", color: "var(--text-muted)", marginTop: "3px" }}>
                        {rule.notes}
                      </div>
                    )}
                  </div>

                  <div style={{ display: "flex", alignItems: "center", gap: "14px" }}>
                    <label className="toggle">
                      <input
                        type="checkbox"
                        checked={rule.auto_install_on_new_version}
                        onChange={() =>
                          toggleBlueprintField(rule.slug, "auto_install_on_new_version")
                        }
                      />
                      <span>Auto-Instalar</span>
                    </label>
                    <label className="toggle">
                      <input
                        type="checkbox"
                        checked={rule.auto_update}
                        onChange={() => toggleBlueprintField(rule.slug, "auto_update")}
                      />
                      <span>Auto-Update</span>
                    </label>
                    <button
                      type="button"
                      className="btn btn-sm btn-danger"
                      onClick={() => removeModrinthRule(rule.slug)}
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </>
        )}

        {/* SUBTAB 3: AI MOD HUB */}
        {subTab === "ai-hub" && (
          <>
            <div className="glass-card">
              <div className="glass-card-header">
                <div>
                  <h3 className="section-title">
                    <span className="status-dot" />
                    <Bot size={15} color="#c4b5fd" />
                    Pasta Linkada para IA (Mods Customizados)
                  </h3>
                  <p className="section-sub">
                    Fale para a IA onde compilar/colocar o <code>.jar</code> e apontar no{" "}
                    <code>automod-manifest.json</code>. O launcher detecta mudanças por hash SHA-256 ou versão e atualiza antes de jogar!
                  </p>
                </div>
              </div>

              <div
                style={{
                  background: "rgba(0,0,0,0.55)",
                  border: "1px solid var(--border-subtle)",
                  padding: "10px 12px",
                  borderRadius: "3px",
                  fontSize: "11.5px",
                  wordBreak: "break-all",
                  marginBottom: "12px",
                }}
              >
                {config.ai_hub_dir}
              </div>

              <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
                <button
                  type="button"
                  className="btn"
                  onClick={() => api.openAiHubFolder()}
                >
                  <FolderOpen size={13} /> Abrir Pasta da IA
                </button>
                <button
                  type="button"
                  className="btn"
                  onClick={handleCopyAiPrompt}
                >
                  <Copy size={13} />
                  {copiedPrompt ? "Prompt Copiado!" : "Copiar Prompt p/ IA"}
                </button>
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={() => setCustomModalOpen(true)}
                >
                  <Plus size={13} /> Adicionar Mod Custom
                </button>
              </div>
            </div>

            <div className="glass-card">
              <h3 className="section-title" style={{ marginBottom: "10px" }}>
                Mods Customizados Registrados ({manifest.custom_mods.length})
              </h3>
              {manifest.custom_mods.length === 0 ? (
                <div style={{ fontSize: "11.5px", color: "var(--text-muted)" }}>
                  Nenhum mod customizado registrado ainda. Adicione um manualmente ou peça para a IA registrar em{" "}
                  <code>automod-manifest.json</code>.
                </div>
              ) : (
                manifest.custom_mods.map((cm) => (
                  <div key={cm.id} className="row-item">
                    <div>
                      <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                        <span style={{ fontSize: "12.5px", fontWeight: 600 }}>{cm.name}</span>
                        <span className="badge lavender">{cm.source_type}</span>
                        <span className="badge">v{cm.version}</span>
                      </div>
                      <div style={{ fontSize: "10.5px", color: "var(--text-muted)", marginTop: "4px" }}>
                        {cm.local_path || cm.download_url || cm.github_repo} • Versões:{" "}
                        {cm.game_versions.join(", ") || "*"}
                      </div>
                    </div>
                    <div style={{ display: "flex", alignItems: "center", gap: "12px" }}>
                      <label className="toggle">
                        <input
                          type="checkbox"
                          checked={cm.auto_update}
                          onChange={() => toggleCustomAutoUpdate(cm.id)}
                        />
                        <span>Auto-Update</span>
                      </label>
                      <button
                        type="button"
                        className="btn btn-sm btn-danger"
                        onClick={() => removeCustomMod(cm.id)}
                      >
                        <Trash2 size={12} />
                      </button>
                    </div>
                  </div>
                ))
              )}
            </div>
          </>
        )}

        {/* SUBTAB 4: INSTALLED MODS */}
        {subTab === "installed" && (
          <div className="glass-card">
            <div className="glass-card-header">
              <div>
                <h3 className="section-title">
                  Mods em {selectedInstance?.name ?? "Instância"}
                </h3>
                <p className="section-sub">
                  Arquivos <code>.jar</code> presentes na pasta <code>mods/</code> desta versão.
                </p>
              </div>
              {selectedInstance && (
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => api.openInstanceFolder(selectedInstance.id)}
                >
                  <FolderOpen size={12} /> Abrir Pasta
                </button>
              )}
            </div>

            {installedMods.length === 0 ? (
              <div style={{ fontSize: "11.5px", color: "var(--text-muted)" }}>
                Nenhum mod instalado nesta instância ainda.
              </div>
            ) : (
              installedMods.map((mod) => (
                <div key={mod.filename} className="row-item">
                  <div>
                    <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                      <span style={{ fontSize: "12px", fontWeight: 600 }}>{mod.name}</span>
                      <span
                        className={`badge ${
                          mod.source === "modrinth"
                            ? "green"
                            : mod.source === "curseforge"
                            ? "amber"
                            : mod.source === "custom"
                            ? "lavender"
                            : ""
                        }`}
                      >
                        {mod.source === "modrinth"
                          ? "Modrinth"
                          : mod.source === "curseforge"
                          ? "CurseForge"
                          : mod.source === "custom"
                          ? "AI Custom"
                          : "Manual"}
                      </span>
                      <span className="badge">{mod.version_number}</span>
                    </div>
                    <div style={{ fontSize: "10.5px", color: "var(--text-muted)", marginTop: "3px" }}>
                      {mod.filename} ({(mod.size_bytes / 1024).toFixed(0)} KB)
                    </div>
                  </div>
                  <div style={{ display: "flex", alignItems: "center", gap: "12px" }}>
                    {mod.slug_or_custom_id && mod.source !== "curseforge" && (
                      <label className="toggle">
                        <input
                          type="checkbox"
                          checked={mod.auto_update}
                          onChange={async () => {
                            if (!selectedInstance || !mod.slug_or_custom_id) return;
                            await api.toggleInstanceModAutoUpdate(
                              selectedInstance.id,
                              mod.slug_or_custom_id,
                              !mod.auto_update
                            );
                            await refreshInstalled();
                          }}
                        />
                        <span>Auto-Update</span>
                      </label>
                    )}
                    <button
                      type="button"
                      className="btn btn-sm btn-danger"
                      onClick={async () => {
                        if (!selectedInstance) return;
                        await api.deleteInstanceMod(selectedInstance.id, mod.filename);
                        await refreshInstalled();
                      }}
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>
                </div>
              ))
            )}
          </div>
        )}
      </div>

      {/* VERSION PICKER MODAL */}
      {pickerMod && (
        <div className="modal-backdrop" onClick={() => setPickerMod(null)}>
          <div
            className="modal-card"
            style={{ maxWidth: "660px" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="glass-card-header">
              <div>
                <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                  <h3 className="section-title">{pickerMod.name}</h3>
                  <span
                    className={`badge ${
                      pickerMod.source === "modrinth" ? "green" : "amber"
                    }`}
                  >
                    {pickerMod.source === "modrinth" ? "Modrinth" : "CurseForge"}
                  </span>
                </div>
                <p className="section-sub">
                  Selecione exatamente qual versão baixar para{" "}
                  <strong>{selectedInstance?.name}</strong> ({selectedInstance?.mc_version} •{" "}
                  {selectedInstance?.loader}).
                </p>
              </div>
              <button
                type="button"
                className="win-btn"
                onClick={() => setPickerMod(null)}
              >
                <X size={15} />
              </button>
            </div>

            <div style={{ display: "flex", justifyContent: "space-between", marginBottom: "12px", gap: "8px" }}>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => openVersionPicker(pickerMod, !pickerFilterAll)}
              >
                {pickerFilterAll
                  ? `Filtrar para ${selectedInstance?.mc_version} (${selectedInstance?.loader})`
                  : "Mostrar todas as versões"}
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => openUrl(pickerMod.website_url)}
              >
                <ExternalLink size={12} /> Página do Mod
              </button>
            </div>

            {pickerLoading ? (
              <div style={{ fontSize: "12px", color: "var(--text-muted)", padding: "14px 0" }}>
                Carregando versões disponíveis...
              </div>
            ) : pickerVersions.length === 0 ? (
              <div style={{ fontSize: "12px", color: "var(--text-muted)", padding: "14px 0" }}>
                Nenhuma versão encontrada para {selectedInstance?.mc_version} ({selectedInstance?.loader}). Clique em &ldquo;Mostrar todas as versões&rdquo; acima para conferir outras versões.
              </div>
            ) : (
              <div style={{ maxHeight: "340px", overflowY: "auto" }}>
                {pickerVersions.map((ver) => {
                  const busy =
                    installingKey ===
                    `${pickerMod.source}:${pickerMod.id}:${ver.version_id}`;
                  return (
                    <div key={ver.version_id} className="row-item">
                      <div style={{ minWidth: 0 }}>
                        <div style={{ display: "flex", alignItems: "center", gap: "7px", flexWrap: "wrap" }}>
                          <span style={{ fontSize: "12px", fontWeight: 600 }}>
                            {ver.name}
                          </span>
                          <span
                            className={`badge ${
                              ver.release_type === "release"
                                ? "green"
                                : ver.release_type === "beta"
                                ? "lavender"
                                : "amber"
                            }`}
                          >
                            {ver.release_type}
                          </span>
                          {ver.file_size > 0 && (
                            <span className="badge">{formatBytes(ver.file_size)}</span>
                          )}
                        </div>
                        <div style={{ fontSize: "10.5px", color: "var(--text-muted)", marginTop: "3px" }}>
                          {ver.filename} • MC: {ver.game_versions.slice(0, 4).join(", ")}
                        </div>
                      </div>

                      <button
                        type="button"
                        className="btn btn-sm btn-primary"
                        disabled={
                          busy ||
                          !selectedInstance ||
                          selectedInstance.loader === "vanilla"
                        }
                        onClick={() => handleDirectInstall(pickerMod, ver.version_id)}
                      >
                        {busy ? (
                          <RefreshCw size={12} className="spin" />
                        ) : (
                          <Download size={12} />
                        )}
                        {busy ? "Baixando..." : "Instalar"}
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      )}

      {/* Add Custom Mod Modal */}
      {customModalOpen && (
        <div className="modal-backdrop" onClick={() => setCustomModalOpen(false)}>
          <div className="modal-card" onClick={(e) => e.stopPropagation()}>
            <div className="glass-card-header">
              <div>
                <h3 className="section-title">
                  <Sparkles size={14} style={{ verticalAlign: "-2px", marginRight: "6px" }} />
                  Registrar Mod Customizado (AI Hub)
                </h3>
              </div>
              <button
                type="button"
                className="win-btn"
                onClick={() => setCustomModalOpen(false)}
              >
                <X size={15} />
              </button>
            </div>

            <form onSubmit={handleAddCustomMod} className="field-grid">
              <div>
                <label className="field-label">Nome do Mod</label>
                <input
                  className="input"
                  value={cName}
                  onChange={(e) => setCName(e.target.value)}
                  placeholder="Ex: VoidCraft Core Mod"
                  required
                />
              </div>

              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "10px" }}>
                <div>
                  <label className="field-label">Versão</label>
                  <input
                    className="input"
                    value={cVersion}
                    onChange={(e) => setCVersion(e.target.value)}
                  />
                </div>
                <div>
                  <label className="field-label">Origem</label>
                  <select
                    className="select"
                    value={cSourceType}
                    onChange={(e) => setCSourceType(e.target.value as CustomModSource)}
                  >
                    <option value="LocalFile">Arquivo Local (.jar)</option>
                    <option value="DirectUrl">URL Direta (.jar)</option>
                    <option value="GithubRelease">GitHub Release</option>
                  </select>
                </div>
              </div>

              {cSourceType === "LocalFile" && (
                <div>
                  <label className="field-label">Caminho do .jar (ou pasta de build)</label>
                  <div style={{ display: "flex", gap: "8px" }}>
                    <input
                      className="input"
                      value={cLocalPath}
                      onChange={(e) => setCLocalPath(e.target.value)}
                      required
                    />
                    <button type="button" className="btn" onClick={handlePickJar}>
                      Procurar
                    </button>
                  </div>
                </div>
              )}

              {cSourceType === "DirectUrl" && (
                <div>
                  <label className="field-label">URL Direta para download do .jar</label>
                  <input
                    className="input"
                    value={cDownloadUrl}
                    onChange={(e) => setCDownloadUrl(e.target.value)}
                    placeholder="https://..."
                    required
                  />
                </div>
              )}

              {cSourceType === "GithubRelease" && (
                <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "10px" }}>
                  <div>
                    <label className="field-label">Repositório (usuario/repo)</label>
                    <input
                      className="input"
                      value={cGithubRepo}
                      onChange={(e) => setCGithubRepo(e.target.value)}
                      placeholder="meuuser/meu-mod"
                      required
                    />
                  </div>
                  <div>
                    <label className="field-label">Filtro do arquivo</label>
                    <input
                      className="input"
                      value={cAssetPattern}
                      onChange={(e) => setCAssetPattern(e.target.value)}
                      placeholder=".jar"
                    />
                  </div>
                </div>
              )}

              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "10px" }}>
                <div>
                  <label className="field-label">Versões MC (* para todas)</label>
                  <input
                    className="input"
                    value={cGameVersions}
                    onChange={(e) => setCGameVersions(e.target.value)}
                    placeholder="* ou 1.21.4, 1.21.1"
                  />
                </div>
                <div>
                  <label className="field-label">Loaders (* para todos)</label>
                  <input
                    className="input"
                    value={cLoaders}
                    onChange={(e) => setCLoaders(e.target.value)}
                    placeholder="fabric, quilt"
                  />
                </div>
              </div>

              <div style={{ display: "flex", justifyContent: "flex-end", gap: "8px", marginTop: "6px" }}>
                <button
                  type="button"
                  className="btn"
                  onClick={() => setCustomModalOpen(false)}
                >
                  Cancelar
                </button>
                <button type="submit" className="btn btn-primary">
                  Salvar no AI Hub
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
