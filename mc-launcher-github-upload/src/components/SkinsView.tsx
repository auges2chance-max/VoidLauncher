import { useEffect, useRef, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  CheckCircle2,
  Copy,
  ExternalLink,
  LogIn,
  LogOut,
  RefreshCw,
  Save,
  Search,
  ShieldCheck,
  Sparkles,
  X,
} from "lucide-react";
import { api } from "../api";
import { SkinViewer3D } from "./SkinViewer3D";
import type {
  AppConfig,
  CosmeticsProfile,
  DeviceCodeStartResponse,
  MicrosoftAccount,
} from "../types";

interface SkinsViewProps {
  config: AppConfig;
  account: MicrosoftAccount | null;
  onAccountChanged: (acc: MicrosoftAccount | null) => void;
  onConfigSaved: (cfg: AppConfig) => Promise<void>;
}

const CAPES = [
  { id: "none", label: "Sem Capa" },
  { id: "void_nebula", label: "Void Nebula" },
  { id: "galactic_prism", label: "Galactic Prism" },
  { id: "ender_crown", label: "Ender Crown" },
];

const WINGS = [
  { id: "none", label: "Sem Asas" },
  { id: "void_wings", label: "Void Wings" },
  { id: "starlight_elytra", label: "Starlight Elytra" },
];

const HATS = [
  { id: "none", label: "Nenhum" },
  { id: "cosmic_halo", label: "Halo Cósmico" },
  { id: "obsidian_crown", label: "Coroa Obsidian" },
];

const AURAS = [
  { color: "#a855f7", label: "Void Purple" },
  { color: "#38bdf8", label: "Ice Cyan" },
  { color: "#4ade80", label: "Emerald" },
  { color: "#f472b6", label: "Nebula Pink" },
  { color: "#facc15", label: "Solar Gold" },
];

export function SkinsView({
  config,
  account,
  onAccountChanged,
  onConfigSaved,
}: SkinsViewProps) {
  const [webLoggingIn, setWebLoggingIn] = useState(false);

  // Fallback Device Code modal
  const [loginModalOpen, setLoginModalOpen] = useState(false);
  const [deviceInfo, setDeviceInfo] = useState<DeviceCodeStartResponse | null>(null);
  const [loginStatus, setLoginStatus] = useState<string>("");
  const [loginError, setLoginError] = useState<string | null>(null);
  const [copiedCode, setCopiedCode] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const pollTimerRef = useRef<number | null>(null);

  // 3D Skin texture state
  const [skinDataUrl, setSkinDataUrl] = useState<string | null>(null);
  const [skinSlim, setSkinSlim] = useState(false);
  const [skinLoading, setSkinLoading] = useState(false);
  const [skinError, setSkinError] = useState<string | null>(null);
  const [nickInput, setNickInput] = useState(config.minecraft_username ?? "");

  // Cosmetics Wardrobe
  const [cosmetics, setCosmetics] = useState<CosmeticsProfile>({
    enabled: true,
    cape: "void_nebula",
    wings: "none",
    hat: "none",
    aura_color: "#a855f7",
    custom_cape_url: null,
    updated_at: "",
  });
  const [savingCosmetics, setSavingCosmetics] = useState(false);
  const [cosmeticsSaved, setCosmeticsSaved] = useState(false);

  function stopPolling() {
    if (pollTimerRef.current !== null) {
      window.clearTimeout(pollTimerRef.current);
      pollTimerRef.current = null;
    }
  }

  useEffect(() => {
    setNickInput(config.minecraft_username ?? "");
  }, [config.minecraft_username]);

  useEffect(() => {
    let cancelled = false;
    async function loadSkin() {
      const targetUser = account?.uuid || account?.username || config.minecraft_username?.trim();
      const directUrl = account?.skin_url || null;
      if (!targetUser && !directUrl) {
        setSkinDataUrl(null);
        setSkinSlim(false);
        return;
      }
      setSkinLoading(true);
      setSkinError(null);
      try {
        const res = await api.fetchMinecraftSkin(targetUser, directUrl);
        if (!cancelled) {
          setSkinDataUrl(res.data_url);
          setSkinSlim(res.slim);
        }
      } catch (err) {
        if (!cancelled) {
          setSkinError(String(err));
        }
      } finally {
        if (!cancelled) setSkinLoading(false);
      }
    }
    loadSkin();
    return () => {
      cancelled = true;
    };
  }, [account?.uuid, account?.skin_url, config.minecraft_username]);

  async function handleLoadSkinByNick(e: React.FormEvent) {
    e.preventDefault();
    const trimmed = nickInput.trim();
    if (!trimmed) return;
    setSkinLoading(true);
    setSkinError(null);
    try {
      const res = await api.fetchMinecraftSkin(trimmed, null);
      setSkinDataUrl(res.data_url);
      setSkinSlim(res.slim);
      await onConfigSaved({
        ...config,
        minecraft_username: res.username || trimmed,
      });
    } catch (err) {
      setSkinError(String(err));
    } finally {
      setSkinLoading(false);
    }
  }

  useEffect(() => {
    api
      .getCosmetics()
      .then((c) => setCosmetics(c))
      .catch(() => {});
    return () => stopPolling();
  }, []);

  async function startWebLoginFlow() {
    setLoginError(null);
    setWebLoggingIn(true);
    try {
      const acc = await api.loginMicrosoftWeb();
      onAccountChanged(acc);
    } catch (err) {
      setLoginError(String(err));
    } finally {
      setWebLoggingIn(false);
    }
  }

  async function startDeviceCodeFallback() {
    setLoginError(null);
    setLoginStatus("Solicitando código de dispositivo Microsoft...");
    setDeviceInfo(null);
    setLoginModalOpen(true);

    try {
      const start = await api.startMicrosoftLogin(config.azure_client_id);
      setDeviceInfo(start);
      setLoginStatus("Aguardando você autorizar no navegador...");
      schedulePoll(start.device_code, start.interval * 1000);
    } catch (err) {
      setLoginError(String(err));
      setLoginStatus("");
    }
  }

  function schedulePoll(deviceCode: string, delayMs: number) {
    stopPolling();
    pollTimerRef.current = window.setTimeout(async () => {
      try {
        const res = await api.pollMicrosoftLogin(config.azure_client_id, deviceCode);
        if (res.status === "pending") {
          schedulePoll(deviceCode, delayMs);
        } else if (res.status === "slow_down") {
          schedulePoll(deviceCode, delayMs + 3000);
        } else if (res.status === "authorized" && res.account) {
          onAccountChanged(res.account);
          setLoginModalOpen(false);
          stopPolling();
        } else {
          setLoginError(res.message || "Falha na autenticação Microsoft.");
          stopPolling();
        }
      } catch (err) {
        setLoginError(String(err));
        stopPolling();
      }
    }, delayMs);
  }

  async function handleRefresh() {
    setRefreshing(true);
    setLoginError(null);
    try {
      const acc = await api.refreshAccount();
      onAccountChanged(acc);
    } catch (err) {
      setLoginError(String(err));
    } finally {
      setRefreshing(false);
    }
  }

  async function handleLogout() {
    await api.logoutAccount();
    onAccountChanged(null);
  }

  async function handleSaveCosmetics() {
    setSavingCosmetics(true);
    setCosmeticsSaved(false);
    try {
      const saved = await api.saveCosmetics(cosmetics);
      setCosmetics(saved);
      setCosmeticsSaved(true);
      setTimeout(() => setCosmeticsSaved(false), 2400);
    } finally {
      setSavingCosmetics(false);
    }
  }

  return (
    <div className="panel-view">
      <div className="panel-container">
        <div className="glass-card">
          <div className="glass-card-header">
            <div>
              <h2 className="section-title">Skins, Conta Microsoft & Cosméticos</h2>
              <p className="section-sub">
                {config.launch_mode !== "direct"
                  ? "Modo Integrado ao Launcher Oficial (Estilo CurseForge): você usa sua conta original logada no Minecraft Launcher Oficial sem precisar de Azure."
                  : "Clique em Entrar para abrir o link oficial da Microsoft direto no seu navegador (igual ao CurseForge) e configure seus cosméticos do Wardrobe."}
              </p>
            </div>
            <div style={{ display: "flex", alignItems: "center", gap: "8px", flexWrap: "wrap" }}>
              {!account && (
                <>
                  <button
                    type="button"
                    className="btn btn-primary"
                    disabled={webLoggingIn}
                    onClick={startWebLoginFlow}
                  >
                    <LogIn size={14} />
                    {webLoggingIn
                      ? "Aguardando navegador..."
                      : "Entrar com Microsoft"}
                  </button>
                  {webLoggingIn && (
                    <button
                      type="button"
                      className="btn btn-danger btn-sm"
                      onClick={() => api.cancelMicrosoftLogin()}
                    >
                      Cancelar
                    </button>
                  )}
                </>
              )}
              {config.launch_mode !== "direct" && !account && (
                <button
                  type="button"
                  className="btn"
                  onClick={() => api.openOfficialLauncher()}
                >
                  <ExternalLink size={14} /> Launcher Oficial
                </button>
              )}
            </div>
          </div>

          {config.launch_mode !== "direct" && (
            <div
              style={{
                padding: "10px 12px",
                borderRadius: "4px",
                border: "1px solid rgba(74, 222, 128, 0.35)",
                background: "rgba(74, 222, 128, 0.08)",
                fontSize: "11.5px",
                color: "#bbf7d0",
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "12px",
              }}
            >
              <span>
                <ShieldCheck size={14} style={{ verticalAlign: "-2px", marginRight: "6px" }} />
                <strong>Modo Conta Original Ativo:</strong> ao clicar em Play, o VoidCraft atualiza seus mods e abre o Minecraft Oficial com o perfil isolado pronto para servidores originais.
              </span>
            </div>
          )}

          {webLoggingIn && (
            <div
              style={{
                marginBottom: "10px",
                padding: "9px 12px",
                borderRadius: "4px",
                border: "1px solid rgba(192, 132, 252, 0.4)",
                background: "rgba(168, 85, 247, 0.12)",
                fontSize: "11.5px",
                color: "#e9d5ff",
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "12px",
              }}
            >
              <span style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                <span className="status-dot lavender" />
                Navegador aberto no login da Microsoft. Clique em &ldquo;Continuar&rdquo; lá para concluir.
              </span>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => api.cancelMicrosoftLogin()}
              >
                Cancelar
              </button>
            </div>
          )}

          {loginError && !loginModalOpen && (
            <div
              style={{
                marginTop: "10px",
                fontSize: "11.5px",
                color: "#fca5a5",
                background: "rgba(248, 113, 113, 0.08)",
                border: "1px solid rgba(248, 113, 113, 0.28)",
                padding: "9px 11px",
                borderRadius: "4px",
                lineHeight: 1.5,
              }}
            >
              {loginError}
            </div>
          )}
        </div>

        {/* Account + Wardrobe Two-Column Layout */}
        <div style={{ display: "grid", gridTemplateColumns: "1.1fr 1.15fr", gap: "16px" }}>
          {/* Left: Interactive 3D Character & Account */}
          <div className="glass-card" style={{ display: "flex", flexDirection: "column", justifyContent: "space-between" }}>
            <div style={{ display: "flex", alignItems: "flex-start", gap: "18px" }}>
              <SkinViewer3D
                skinDataUrl={skinDataUrl}
                slim={skinSlim}
                cosmetics={cosmetics}
              />

              <div style={{ flex: 1, minWidth: 0 }}>
                {account ? (
                  <>
                    <div style={{ display: "flex", alignItems: "center", gap: "8px", flexWrap: "wrap", marginBottom: "8px" }}>
                      <h3 style={{ margin: 0, fontSize: "17px" }}>{account.username}</h3>
                      {account.owns_minecraft && (
                        <span className="badge green">
                          <ShieldCheck size={12} /> Original
                        </span>
                      )}
                    </div>
                    <div style={{ fontSize: "10.5px", color: "var(--text-muted)", lineHeight: 1.7, wordBreak: "break-all" }}>
                      <div>UUID: {account.uuid}</div>
                      <div>XUID: {account.xuid}</div>
                    </div>
                    <div style={{ display: "flex", gap: "8px", marginTop: "14px", flexWrap: "wrap" }}>
                      <button
                        type="button"
                        className="btn btn-sm"
                        onClick={handleRefresh}
                        disabled={refreshing}
                      >
                        <RefreshCw size={12} />
                        {refreshing ? "Renovando..." : "Atualizar"}
                      </button>
                      <button
                        type="button"
                        className="btn btn-sm btn-danger"
                        onClick={handleLogout}
                      >
                        <LogOut size={12} /> Sair
                      </button>
                    </div>
                  </>
                ) : config.launch_mode !== "direct" ? (
                  <div>
                    <div style={{ fontSize: "13px", fontWeight: 600, marginBottom: "6px" }}>
                      Preview 3D da sua Skin Original
                    </div>
                    <p className="section-sub" style={{ marginBottom: "12px" }}>
                      Digite o nick da sua conta original para carregar sua skin real no boneco 3D e girar para testar capas e cosméticos.
                    </p>
                    <form onSubmit={handleLoadSkinByNick} style={{ display: "flex", flexDirection: "column", gap: "8px" }}>
                      <input
                        className="input"
                        value={nickInput}
                        onChange={(e) => setNickInput(e.target.value)}
                        placeholder="Seu nick do Minecraft..."
                      />
                      <button
                        type="submit"
                        className="btn btn-primary btn-sm"
                        disabled={skinLoading}
                      >
                        <Search size={12} />
                        {skinLoading ? "Carregando Skin..." : "Carregar Minha Skin"}
                      </button>
                    </form>
                    {skinError && (
                      <div style={{ marginTop: "8px", fontSize: "10.5px", color: "#fca5a5" }}>
                        {skinError}
                      </div>
                    )}
                    {config.minecraft_username && !skinError && (
                      <div style={{ marginTop: "10px", fontSize: "11px", color: "#86efac" }}>
                        Skin carregada: <strong>{config.minecraft_username}</strong> ({skinSlim ? "Slim" : "Clássica"})
                      </div>
                    )}
                  </div>
                ) : (
                  <div>
                    <div style={{ fontSize: "13px", fontWeight: 600, marginBottom: "6px" }}>
                      Conta não conectada
                    </div>
                    <p className="section-sub" style={{ marginBottom: "14px" }}>
                      Clique abaixo para abrir o login oficial da Microsoft direto no seu navegador e entrar com sua conta original.
                    </p>
                    <div style={{ display: "flex", flexDirection: "column", gap: "8px", alignItems: "flex-start" }}>
                      <button
                        type="button"
                        className="btn btn-primary btn-sm"
                        disabled={webLoggingIn}
                        onClick={startWebLoginFlow}
                      >
                        <LogIn size={13} />
                        {webLoggingIn ? "Aguardando navegador..." : "Entrar com Microsoft"}
                      </button>
                      {config.azure_client_id.trim() && (
                        <button
                          type="button"
                          className="link-subtle-btn"
                          style={{ fontSize: "10px", paddingLeft: 0 }}
                          onClick={startDeviceCodeFallback}
                        >
                          Ou entrar via código no navegador
                        </button>
                      )}
                    </div>
                  </div>
                )}
              </div>
            </div>

            <div
              style={{
                marginTop: "16px",
                paddingTop: "12px",
                borderTop: "1px solid var(--border-subtle)",
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
                fontSize: "11px",
                color: "var(--text-muted)",
              }}
            >
              <span>Preview com cosméticos ativos:</span>
              <span className="badge lavender">
                {CAPES.find((c) => c.id === cosmetics.cape)?.label ?? "Capa"}
              </span>
            </div>
          </div>

          {/* Right: Wardrobe & Cosméticos */}
          <div className="glass-card">
            <div className="glass-card-header">
              <div>
                <h3 className="section-title">
                  <Sparkles size={15} color="#c084fc" /> Wardrobe & Cosméticos
                </h3>
                <p className="section-sub">
                  Salvo em <code>voidcraft-cosmetics.json</code> no AI Hub para o seu futuro mod de cosméticos ler automaticamente.
                </p>
              </div>
              <span className="badge green">Pronto p/ Mod</span>
            </div>

            <div className="field-grid">
              <label className="toggle" style={{ color: "#ffffff", fontSize: "12px" }}>
                <input
                  type="checkbox"
                  checked={cosmetics.enabled}
                  onChange={(e) =>
                    setCosmetics((c) => ({ ...c, enabled: e.target.checked }))
                  }
                />
                <span>Ativar cosméticos customizados no perfil</span>
              </label>

              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "10px" }}>
                <div>
                  <label className="field-label">Capa (Cape)</label>
                  <select
                    className="select"
                    value={cosmetics.cape}
                    onChange={(e) =>
                      setCosmetics((c) => ({ ...c, cape: e.target.value }))
                    }
                  >
                    {CAPES.map((cp) => (
                      <option key={cp.id} value={cp.id}>
                        {cp.label}
                      </option>
                    ))}
                  </select>
                </div>

                <div>
                  <label className="field-label">Asas / Back</label>
                  <select
                    className="select"
                    value={cosmetics.wings}
                    onChange={(e) =>
                      setCosmetics((c) => ({ ...c, wings: e.target.value }))
                    }
                  >
                    {WINGS.map((w) => (
                      <option key={w.id} value={w.id}>
                        {w.label}
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              <div>
                <label className="field-label">Chapéu / Acessório</label>
                <select
                  className="select"
                  value={cosmetics.hat}
                  onChange={(e) =>
                    setCosmetics((c) => ({ ...c, hat: e.target.value }))
                  }
                >
                  {HATS.map((h) => (
                    <option key={h.id} value={h.id}>
                      {h.label}
                    </option>
                  ))}
                </select>
              </div>

              <div>
                <label className="field-label">Cor da Aura / Brilho</label>
                <div style={{ display: "flex", alignItems: "center", gap: "10px" }}>
                  {AURAS.map((a) => (
                    <button
                      key={a.color}
                      type="button"
                      title={a.label}
                      onClick={() =>
                        setCosmetics((c) => ({ ...c, aura_color: a.color }))
                      }
                      style={{
                        width: 26,
                        height: 26,
                        borderRadius: "50%",
                        backgroundColor: a.color,
                        border:
                          cosmetics.aura_color === a.color
                            ? "2px solid #ffffff"
                            : "2px solid rgba(255,255,255,0.2)",
                        boxShadow:
                          cosmetics.aura_color === a.color
                            ? `0 0 12px ${a.color}`
                            : "none",
                        cursor: "pointer",
                      }}
                    />
                  ))}
                </div>
              </div>

              <div style={{ display: "flex", justifyContent: "flex-end", marginTop: "6px" }}>
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={handleSaveCosmetics}
                  disabled={savingCosmetics}
                >
                  <Save size={13} />
                  {cosmeticsSaved
                    ? "Salvo no AI Hub!"
                    : savingCosmetics
                    ? "Salvando..."
                    : "Salvar Cosméticos"}
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* Optional Fallback Device Code Modal */}
      {loginModalOpen && (
        <div
          className="modal-backdrop"
          onClick={() => {
            stopPolling();
            setLoginModalOpen(false);
          }}
        >
          <div className="modal-card" onClick={(e) => e.stopPropagation()}>
            <div className="glass-card-header">
              <div>
                <h3 className="section-title">Login Microsoft (Código Alternativo)</h3>
                <p className="section-sub">
                  Autorize no site oficial da Microsoft com sua conta original.
                </p>
              </div>
              <button
                type="button"
                className="win-btn"
                onClick={() => {
                  stopPolling();
                  setLoginModalOpen(false);
                }}
              >
                <X size={15} />
              </button>
            </div>

            {deviceInfo && (
              <div style={{ display: "flex", flexDirection: "column", gap: "14px" }}>
                <div
                  style={{
                    background: "rgba(0,0,0,0.6)",
                    border: "1px solid var(--border-thin)",
                    borderRadius: "4px",
                    padding: "16px",
                    textAlign: "center",
                  }}
                >
                  <div style={{ fontSize: "11px", color: "var(--text-muted)", marginBottom: "6px" }}>
                    Código de Verificação
                  </div>
                  <div
                    style={{
                      fontSize: "26px",
                      fontWeight: 700,
                      letterSpacing: "0.18em",
                      color: "#ffffff",
                    }}
                  >
                    {deviceInfo.user_code}
                  </div>
                </div>

                <div style={{ display: "flex", gap: "10px", justifyContent: "center" }}>
                  <button
                    type="button"
                    className="btn"
                    onClick={async () => {
                      await navigator.clipboard.writeText(deviceInfo.user_code);
                      setCopiedCode(true);
                      setTimeout(() => setCopiedCode(false), 2000);
                    }}
                  >
                    {copiedCode ? <CheckCircle2 size={13} /> : <Copy size={13} />}
                    {copiedCode ? "Copiado!" : "Copiar Código"}
                  </button>
                  <button
                    type="button"
                    className="btn btn-primary"
                    onClick={() => openUrl(deviceInfo.verification_uri)}
                  >
                    <ExternalLink size={13} /> Abrir microsoft.com/link
                  </button>
                </div>
              </div>
            )}

            {loginStatus && (
              <div
                style={{
                  marginTop: "14px",
                  fontSize: "11.5px",
                  color: "#ddd6fe",
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                  gap: "8px",
                }}
              >
                <span className="status-dot lavender" />
                <span>{loginStatus}</span>
              </div>
            )}

            {loginError && (
              <div
                style={{
                  marginTop: "14px",
                  fontSize: "11.5px",
                  color: "#fca5a5",
                  background: "rgba(248, 113, 113, 0.08)",
                  border: "1px solid rgba(248, 113, 113, 0.3)",
                  padding: "10px",
                  borderRadius: "3px",
                  lineHeight: 1.5,
                }}
              >
                {loginError}
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
