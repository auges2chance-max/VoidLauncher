import { useState } from "react";
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  Bot,
  ChevronDown,
  ChevronRight,
  Cpu,
  ExternalLink,
  FolderOpen,
  KeyRound,
  Package,
  Save,
} from "lucide-react";
import type { AppConfig } from "../types";

interface SettingsViewProps {
  config: AppConfig;
  onSaveConfig: (next: AppConfig) => Promise<void>;
}

export function SettingsView({ config, onSaveConfig }: SettingsViewProps) {
  const [draft, setDraft] = useState<AppConfig>(config);
  const [saving, setSaving] = useState(false);
  const [savedNotice, setSavedNotice] = useState(false);
  const [guideOpen, setGuideOpen] = useState(false);

  async function handleSave(e: React.FormEvent) {
    e.preventDefault();
    setSaving(true);
    setSavedNotice(false);
    try {
      await onSaveConfig({
        ...draft,
        remote_manifest_url: draft.remote_manifest_url?.trim() || null,
        custom_java_path: draft.custom_java_path?.trim() || null,
        curseforge_api_key: draft.curseforge_api_key?.trim() || null,
      });
      setSavedNotice(true);
      setTimeout(() => setSavedNotice(false), 2400);
    } finally {
      setSaving(false);
    }
  }

  async function pickAiHubDir() {
    const picked = await openFileDialog({ directory: true, multiple: false });
    if (typeof picked === "string") {
      setDraft((d) => ({ ...d, ai_hub_dir: picked }));
    }
  }

  async function pickJavaExe() {
    const picked = await openFileDialog({
      multiple: false,
      filters: [{ name: "Java Executable", extensions: ["exe"] }],
    });
    if (typeof picked === "string") {
      setDraft((d) => ({ ...d, custom_java_path: picked }));
    }
  }

  return (
    <div className="panel-view">
      <form onSubmit={handleSave} className="panel-container">
        <div className="glass-card">
          <div className="glass-card-header" style={{ marginBottom: 0 }}>
            <div>
              <h2 className="section-title">Configurações do Launcher</h2>
              <p className="section-sub">
                Configure sua autenticação Microsoft, pasta AI Mod Hub, manifesto compartilhado e memória Java.
              </p>
            </div>
            <button type="submit" className="btn btn-primary" disabled={saving}>
              <Save size={13} />
              {savedNotice ? "Salvo!" : saving ? "Salvando..." : "Salvar Alterações"}
            </button>
          </div>
        </div>

        {/* Microsoft Auth & Launch Mode */}
        <div className="glass-card">
          <h3 className="section-title" style={{ marginBottom: "10px" }}>
            <KeyRound size={15} color="#c4b5fd" /> Modo de Inicialização & Conta Original
          </h3>
          <div className="field-grid">
            <div>
              <label className="field-label">Modo ao clicar em Play</label>
              <select
                className="select"
                value={draft.launch_mode ?? "official_launcher"}
                onChange={(e) =>
                  setDraft((d) => ({
                    ...d,
                    launch_mode: e.target.value as "official_launcher" | "direct",
                  }))
                }
              >
                <option value="official_launcher">
                  Launcher Oficial (Estilo CurseForge — Conta Original sem Azure)
                </option>
                <option value="direct">
                  Direto pelo VoidCraft (Requer Azure Client ID aprovado)
                </option>
              </select>
            </div>

            {draft.launch_mode === "direct" && (
              <>
                <div>
                  <label className="field-label">Azure Application (Client) ID</label>
                  <input
                    className="input"
                    value={draft.azure_client_id}
                    onChange={(e) =>
                      setDraft((d) => ({ ...d, azure_client_id: e.target.value }))
                    }
                    placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"
                  />
                </div>

                <div>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => setGuideOpen((o) => !o)}
                  >
                    {guideOpen ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
                    Como registrar e aprovar seu Client ID na Microsoft / Mojang
                  </button>

                  {guideOpen && (
                    <div
                      style={{
                        marginTop: "10px",
                        padding: "12px",
                        border: "1px solid var(--border-subtle)",
                        background: "rgba(0,0,0,0.45)",
                        borderRadius: "3px",
                        fontSize: "11px",
                        color: "var(--text-muted)",
                        lineHeight: 1.7,
                      }}
                    >
                      <div>1. Acesse o Azure Portal → Microsoft Entra ID → App registrations → New registration.</div>
                      <div>2. Em Tipos de conta, escolha <strong>Personal Microsoft accounts only</strong> (ou Multitenant + Personal).</div>
                      <div>3. Em Authentication → <strong>Add a platform → Mobile and desktop applications</strong>, adicione a Redirect URI <code>http://localhost</code> (para a janela web) e ative <strong>Allow public client flows: Yes</strong>.</div>
                      <div>4. Copie o <strong>Application (client) ID</strong> e cole acima.</div>
                      <div>
                        5. Importante: a Mojang bloqueia Client IDs novos com erro 403 até que você envie o formulário oficial de aprovação da API do Minecraft (<code>aka.ms/AppRegInfo</code>).
                      </div>
                      <div style={{ marginTop: "8px" }}>
                        <button
                          type="button"
                          className="btn btn-sm"
                          onClick={() => openUrl("https://aka.ms/AppRegInfo")}
                        >
                          <ExternalLink size={12} /> Abrir aka.ms/AppRegInfo
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              </>
            )}
          </div>
        </div>

        {/* AI Mod Hub & Sync */}
        <div className="glass-card">
          <h3 className="section-title" style={{ marginBottom: "10px" }}>
            <Bot size={15} color="#c4b5fd" /> AI Mod Hub & Sincronização entre Amigos
          </h3>
          <div className="field-grid">
            <div>
              <label className="field-label">Pasta Local do AI Mod Hub</label>
              <div style={{ display: "flex", gap: "8px" }}>
                <input
                  className="input"
                  value={draft.ai_hub_dir}
                  onChange={(e) =>
                    setDraft((d) => ({ ...d, ai_hub_dir: e.target.value }))
                  }
                />
                <button type="button" className="btn" onClick={pickAiHubDir}>
                  <FolderOpen size={13} /> Pasta
                </button>
              </div>
            </div>

            <div>
              <label className="field-label">
                URL Remota do Manifesto (Opcional — ex: Raw GitHub URL para seus amigos sincronizarem)
              </label>
              <input
                className="input"
                value={draft.remote_manifest_url ?? ""}
                onChange={(e) =>
                  setDraft((d) => ({
                    ...d,
                    remote_manifest_url: e.target.value,
                  }))
                }
                placeholder="https://raw.githubusercontent.com/seu-user/seu-pack/main/automod-manifest.json"
              />
            </div>
          </div>
        </div>

        {/* Mod Sources (Modrinth & CurseForge) */}
        <div className="glass-card">
          <h3 className="section-title" style={{ marginBottom: "10px" }}>
            <Package size={15} color="#c4b5fd" /> Fontes de Mods (Modrinth & CurseForge)
          </h3>
          <div className="field-grid">
            <div>
              <label className="field-label">
                CurseForge API Key (Opcional — o launcher já funciona sem chave via mirror; insira uma chave de console.curseforge.com se preferir acesso direto)
              </label>
              <input
                className="input"
                type="password"
                value={draft.curseforge_api_key ?? ""}
                onChange={(e) =>
                  setDraft((d) => ({
                    ...d,
                    curseforge_api_key: e.target.value,
                  }))
                }
                placeholder="Opcional ($2a$10$...)"
              />
            </div>
          </div>
        </div>

        {/* Java & Memory */}
        <div className="glass-card">
          <h3 className="section-title" style={{ marginBottom: "10px" }}>
            <Cpu size={15} color="#c4b5fd" /> Java & Desempenho
          </h3>
          <div className="field-grid">
            <div>
              <label className="field-label">
                Memória RAM alocada: <strong>{(draft.ram_mb / 1024).toFixed(1)} GB ({draft.ram_mb} MB)</strong>
              </label>
              <input
                type="range"
                min={2048}
                max={16384}
                step={512}
                value={draft.ram_mb}
                onChange={(e) =>
                  setDraft((d) => ({ ...d, ram_mb: Number(e.target.value) }))
                }
                style={{ width: "100%" }}
              />
            </div>

            <div>
              <label className="field-label">Argumentos JVM</label>
              <input
                className="input"
                value={draft.jvm_args}
                onChange={(e) =>
                  setDraft((d) => ({ ...d, jvm_args: e.target.value }))
                }
              />
            </div>

            <div>
              <label className="field-label">
                Java Personalizado (opcional — deixe vazio para baixar Temurin 17/21 automaticamente)
              </label>
              <div style={{ display: "flex", gap: "8px" }}>
                <input
                  className="input"
                  value={draft.custom_java_path ?? ""}
                  onChange={(e) =>
                    setDraft((d) => ({ ...d, custom_java_path: e.target.value }))
                  }
                  placeholder="Automático (Eclipse Temurin JRE)"
                />
                <button type="button" className="btn" onClick={pickJavaExe}>
                  Procurar
                </button>
              </div>
            </div>
          </div>
        </div>
      </form>
    </div>
  );
}
