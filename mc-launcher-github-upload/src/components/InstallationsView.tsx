import { useEffect, useState } from "react";
import {
  Folder,
  Layers,
  Play,
  Plus,
  RefreshCw,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../api";
import type {
  AiManifest,
  Instance,
  LoaderVersionItem,
  McVersionItem,
  ModLoader,
  ModSyncResult,
} from "../types";

interface NewVersionModalProps {
  open: boolean;
  manifest: AiManifest | null;
  onClose: () => void;
  onCreated: (instance: Instance, sync: ModSyncResult) => void;
}

export function NewVersionModal({
  open,
  manifest,
  onClose,
  onCreated,
}: NewVersionModalProps) {
  const [name, setName] = useState("Pack VoidCraft");
  const [mcVersion, setMcVersion] = useState("1.21.4");
  const [loader, setLoader] = useState<ModLoader>("fabric");
  const [loaderVersion, setLoaderVersion] = useState("");
  const [autoMods, setAutoMods] = useState(true);
  const [showSnapshots, setShowSnapshots] = useState(false);

  const [mcVersions, setMcVersions] = useState<McVersionItem[]>([]);
  const [loaderVersions, setLoaderVersions] = useState<LoaderVersionItem[]>([]);
  const [creating, setCreating] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    api
      .fetchMcVersions()
      .then((list) => setMcVersions(list))
      .catch(() => {});
  }, [open]);

  useEffect(() => {
    if (!open || loader === "vanilla") {
      setLoaderVersions([]);
      setLoaderVersion("");
      return;
    }
    api
      .fetchLoaderVersions(loader, mcVersion)
      .then((list) => {
        setLoaderVersions(list);
        const firstStable = list.find((l) => l.stable) ?? list[0];
        setLoaderVersion(firstStable ? firstStable.version : "");
      })
      .catch(() => setLoaderVersions([]));
  }, [open, loader, mcVersion]);

  if (!open) return null;

  const filteredVersions = mcVersions.filter((v) =>
    showSnapshots ? true : v.version_type === "release"
  );

  const autoInstallList =
    manifest?.modrinth_mods.filter((m) => m.auto_install_on_new_version) ?? [];
  const excludedList =
    manifest?.modrinth_mods.filter((m) => !m.auto_install_on_new_version) ?? [];
  const customAutoList =
    manifest?.custom_mods.filter((c) => c.auto_install_on_new_version) ?? [];

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    setErr(null);
    setCreating(true);
    try {
      const resp = await api.createInstanceWithAutomods({
        name: name.trim() || `Minecraft ${mcVersion}`,
        mc_version: mcVersion,
        loader,
        loader_version: loaderVersion || null,
        ram_mb: null,
        auto_mods_enabled: autoMods,
      });
      onCreated(resp.instance, resp.sync_result);
      onClose();
    } catch (error) {
      setErr(String(error));
    } finally {
      setCreating(false);
    }
  }

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="glass-card-header">
          <div>
            <h3 className="section-title">Nova Versão / Instância</h3>
            <p className="section-sub">
              Ao criar, o launcher instala os Auto-Mods do Modrinth + AI Mod Hub automaticamente.
            </p>
          </div>
          <button type="button" className="win-btn" onClick={onClose}>
            <X size={15} />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="field-grid">
          <div>
            <label className="field-label">Nome da Instância</label>
            <input
              className="input"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Ex: Survival Amigos 1.21.4"
              required
            />
          </div>

          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "12px" }}>
            <div>
              <div
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                  marginBottom: "5px",
                }}
              >
                <label className="field-label" style={{ marginBottom: 0 }}>
                  Versão do Minecraft
                </label>
                <label
                  style={{
                    fontSize: "10px",
                    color: "var(--text-muted)",
                    display: "flex",
                    alignItems: "center",
                    gap: "4px",
                    cursor: "pointer",
                  }}
                >
                  <input
                    type="checkbox"
                    checked={showSnapshots}
                    onChange={(e) => setShowSnapshots(e.target.checked)}
                  />
                  Snapshots
                </label>
              </div>
              {filteredVersions.length > 0 ? (
                <select
                  className="select"
                  value={mcVersion}
                  onChange={(e) => setMcVersion(e.target.value)}
                >
                  {filteredVersions.slice(0, 80).map((v) => (
                    <option key={v.id} value={v.id}>
                      {v.id} ({v.version_type})
                    </option>
                  ))}
                </select>
              ) : (
                <input
                  className="input"
                  value={mcVersion}
                  onChange={(e) => setMcVersion(e.target.value)}
                />
              )}
            </div>

            <div>
              <label className="field-label">Modloader</label>
              <select
                className="select"
                value={loader}
                onChange={(e) => setLoader(e.target.value as ModLoader)}
              >
                <option value="fabric">Fabric</option>
                <option value="quilt">Quilt</option>
                <option value="vanilla">Vanilla (Sem Mods)</option>
              </select>
            </div>
          </div>

          {loader !== "vanilla" && (
            <div>
              <label className="field-label">
                Versão do {loader === "fabric" ? "Fabric" : "Quilt"} Loader
              </label>
              {loaderVersions.length > 0 ? (
                <select
                  className="select"
                  value={loaderVersion}
                  onChange={(e) => setLoaderVersion(e.target.value)}
                >
                  {loaderVersions.slice(0, 20).map((lv) => (
                    <option key={lv.version} value={lv.version}>
                      {lv.version} {lv.stable ? "(Estável)" : ""}
                    </option>
                  ))}
                </select>
              ) : (
                <input
                  className="input"
                  value={loaderVersion}
                  onChange={(e) => setLoaderVersion(e.target.value)}
                  placeholder="Automático (mais recente)"
                />
              )}
            </div>
          )}

          {loader !== "vanilla" && (
            <div
              className="glass-card"
              style={{ padding: "12px 14px", background: "rgba(255,255,255,0.03)" }}
            >
              <label className="toggle" style={{ color: "#ffffff", fontSize: "12px" }}>
                <input
                  type="checkbox"
                  checked={autoMods}
                  onChange={(e) => setAutoMods(e.target.checked)}
                />
                <span>
                  <Sparkles size={13} style={{ verticalAlign: "-2px", marginRight: "5px" }} />
                  Baixar Auto-Mods do Modrinth + AI Hub automaticamente
                </span>
              </label>

              {autoMods && (
                <div style={{ marginTop: "10px", fontSize: "11px", color: "var(--text-muted)" }}>
                  <div>
                    • Serão instalados automaticamente:{" "}
                    <strong style={{ color: "#86efac" }}>
                      {autoInstallList.length} mods Modrinth
                    </strong>
                    {customAutoList.length > 0 && (
                      <>
                        {" "}
                        +{" "}
                        <strong style={{ color: "#ddd6fe" }}>
                          {customAutoList.length} mods custom (AI Hub)
                        </strong>
                      </>
                    )}
                  </div>
                  {excludedList.length > 0 && (
                    <div style={{ marginTop: "4px" }}>
                      • Ignorados (não baixar automaticamente):{" "}
                      <span style={{ color: "#fde68a" }}>
                        {excludedList.map((m) => m.name).join(", ")}
                      </span>
                    </div>
                  )}
                </div>
              )}
            </div>
          )}

          {err && (
            <div style={{ fontSize: "11px", color: "#fca5a5" }}>{err}</div>
          )}

          <div style={{ display: "flex", justifyContent: "flex-end", gap: "10px", marginTop: "6px" }}>
            <button type="button" className="btn" onClick={onClose} disabled={creating}>
              Cancelar
            </button>
            <button type="submit" className="btn btn-primary" disabled={creating}>
              {creating ? "Criando & Baixando Mods..." : "Criar & Instalar Auto-Mods"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

interface InstallationsViewProps {
  instances: Instance[];
  selectedInstanceId: string | null;
  lastSyncSummary: ModSyncResult | null;
  onSelect: (id: string) => void;
  onPlay: (id: string) => void;
  onSync: (id: string) => void;
  onDelete: (id: string) => void;
  onOpenFolder: (id: string) => void;
  onOpenCreateModal: () => void;
}

export function InstallationsView({
  instances,
  selectedInstanceId,
  lastSyncSummary,
  onSelect,
  onPlay,
  onSync,
  onDelete,
  onOpenFolder,
  onOpenCreateModal,
}: InstallationsViewProps) {
  return (
    <div className="panel-view">
      <div className="panel-container">
        <div className="glass-card">
          <div className="glass-card-header" style={{ marginBottom: 0 }}>
            <div>
              <h2 className="section-title">
                <Layers size={15} color="#c4b5fd" /> Installations / Versões
              </h2>
              <p className="section-sub">
                Crie versões novas com instalação automática dos seus mods padrão do Modrinth e mods custom da IA.
              </p>
            </div>
            <button type="button" className="btn btn-primary" onClick={onOpenCreateModal}>
              <Plus size={14} /> Nova Versão
            </button>
          </div>
        </div>

        {lastSyncSummary && (
          <div className="glass-card" style={{ borderColor: "rgba(196, 181, 253, 0.3)" }}>
            <div style={{ fontSize: "12px", fontWeight: 600, marginBottom: "6px" }}>
              Última sincronização de Auto-Mods
            </div>
            <div style={{ fontSize: "11px", color: "var(--text-muted)", lineHeight: 1.6 }}>
              {lastSyncSummary.installed.length > 0 && (
                <div>
                  <strong style={{ color: "#86efac" }}>Instalados:</strong>{" "}
                  {lastSyncSummary.installed.join(", ")}
                </div>
              )}
              {lastSyncSummary.updated.length > 0 && (
                <div>
                  <strong style={{ color: "#ddd6fe" }}>Atualizados:</strong>{" "}
                  {lastSyncSummary.updated.join(", ")}
                </div>
              )}
              {lastSyncSummary.skipped.length > 0 && (
                <div>
                  <strong style={{ color: "#fde68a" }}>Ignorados (regra):</strong>{" "}
                  {lastSyncSummary.skipped.join(", ")}
                </div>
              )}
              {lastSyncSummary.unavailable.length > 0 && (
                <div>
                  <span>Sem build compatível:</span>{" "}
                  {lastSyncSummary.unavailable.join(", ")}
                </div>
              )}
              {lastSyncSummary.errors.length > 0 && (
                <div style={{ color: "#fca5a5" }}>
                  <strong>Avisos:</strong> {lastSyncSummary.errors.join(" | ")}
                </div>
              )}
            </div>
          </div>
        )}

        <div className="glass-card">
          {instances.map((inst) => {
            const isSelected = inst.id === selectedInstanceId;
            return (
              <div
                key={inst.id}
                className="row-item"
                style={{
                  borderColor: isSelected
                    ? "rgba(255, 255, 255, 0.42)"
                    : "var(--border-subtle)",
                }}
              >
                <div style={{ cursor: "pointer" }} onClick={() => onSelect(inst.id)}>
                  <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                    <span
                      className="status-dot"
                      style={{
                        opacity: isSelected ? 1 : 0.25,
                      }}
                    />
                    <span style={{ fontSize: "13px", fontWeight: 600 }}>{inst.name}</span>
                    <span className="badge">{inst.mc_version}</span>
                    <span className="badge lavender">{inst.loader}</span>
                    {inst.auto_mods_enabled && (
                      <span className="badge green">Auto-Mod ON</span>
                    )}
                  </div>
                  <div style={{ fontSize: "11px", color: "var(--text-muted)", marginTop: "4px" }}>
                    ID: {inst.id}
                    {inst.loader_version ? ` • Loader ${inst.loader_version}` : ""}
                  </div>
                </div>

                <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                  <button
                    type="button"
                    className="btn btn-sm btn-primary"
                    onClick={() => onPlay(inst.id)}
                  >
                    <Play size={12} /> Play
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm"
                    title="Sincronizar e atualizar mods agora"
                    onClick={() => onSync(inst.id)}
                  >
                    <RefreshCw size={12} /> Sync
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm"
                    title="Abrir pasta"
                    onClick={() => onOpenFolder(inst.id)}
                  >
                    <Folder size={12} />
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm btn-danger"
                    title="Excluir instalação"
                    onClick={() => onDelete(inst.id)}
                  >
                    <Trash2 size={12} />
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
