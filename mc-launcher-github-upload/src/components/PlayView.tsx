import { useEffect, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  ArrowRight,
  ChevronDown,
  ExternalLink,
  Folder,
  Newspaper,
  Package,
  Play,
  Plus,
  RefreshCw,
  SlidersHorizontal,
  Sparkles,
  Terminal,
  Trash2,
  UserCheck,
  UserPlus,
  X,
} from "lucide-react";
import { api } from "../api";
import type {
  FriendEntry,
  Instance,
  LaunchProgressEvent,
  MicrosoftAccount,
  OfficialNewsItem,
  PatchNoteDetail,
} from "../types";

interface PlayViewProps {
  instances: Instance[];
  selectedInstance: Instance | null;
  account: MicrosoftAccount | null;
  launchMode?: "official_launcher" | "direct";
  friends: FriendEntry[];
  focusFriendsTick: number;
  launching: boolean;
  webLoggingIn: boolean;
  progress: LaunchProgressEvent | null;
  logs: string[];
  errorMsg: string | null;
  onSelectInstance: (id: string) => void;
  onLaunch: () => void;
  onOpenInstanceFolder: () => void;
  onOpenNewVersionModal: () => void;
  onGoToSkins: () => void;
  onQuickWebLogin: () => void;
  onGoToMods: () => void;
  onGoToSettings: () => void;
  onSyncNow: () => void;
  onAddFriend: (username: string) => Promise<void>;
  onRemoveFriend: (id: string) => Promise<void>;
}

function sanitizePatchHtml(html: string): string {
  return html
    .replace(/<script[\s\S]*?>[\s\S]*?<\/script>/gi, "")
    .replace(/<iframe[\s\S]*?>[\s\S]*?<\/iframe>/gi, "")
    .replace(/on\w+="[^"]*"/gi, "");
}

function formatLoaderLabel(loader?: string): string {
  if (!loader) return "Fabric";
  if (loader === "neoforge") return "NeoForge";
  return loader.charAt(0).toUpperCase() + loader.slice(1);
}

export function PlayView({
  instances,
  selectedInstance,
  account,
  launchMode = "official_launcher",
  friends,
  focusFriendsTick,
  launching,
  webLoggingIn,
  progress,
  logs,
  errorMsg,
  onSelectInstance,
  onLaunch,
  onOpenInstanceFolder,
  onOpenNewVersionModal,
  onGoToSkins,
  onQuickWebLogin,
  onGoToMods,
  onGoToSettings,
  onSyncNow,
  onAddFriend,
  onRemoveFriend,
}: PlayViewProps) {
  const [popoverOpen, setPopoverOpen] = useState(false);
  const [quickMenuOpen, setQuickMenuOpen] = useState(false);
  const [showLogs, setShowLogs] = useState(false);

  // Official Mojang News
  const [news, setNews] = useState<OfficialNewsItem[]>([]);
  const [newsLoading, setNewsLoading] = useState(true);
  const [allNewsOpen, setAllNewsOpen] = useState(false);
  const [selectedNews, setSelectedNews] = useState<OfficialNewsItem | null>(null);
  const [patchDetail, setPatchDetail] = useState<PatchNoteDetail | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);

  // Friends widget
  const [addingFriend, setAddingFriend] = useState(false);
  const [friendInput, setFriendInput] = useState("");
  const [allFriendsOpen, setAllFriendsOpen] = useState(false);

  useEffect(() => {
    setNewsLoading(true);
    api
      .fetchOfficialNews(12)
      .then((items) => setNews(items))
      .catch(() => {})
      .finally(() => setNewsLoading(false));
  }, []);

  useEffect(() => {
    if (focusFriendsTick > 0) {
      setAddingFriend(true);
    }
  }, [focusFriendsTick]);

  async function openNewsDetail(item: OfficialNewsItem) {
    setSelectedNews(item);
    setPatchDetail(null);
    if (!item.content_path) return;
    setDetailLoading(true);
    try {
      const detail = await api.fetchPatchNoteDetail(item.content_path);
      setPatchDetail(detail);
    } catch {
      // Fallback to short_text already shown in modal
    } finally {
      setDetailLoading(false);
    }
  }

  async function handleFriendSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!friendInput.trim()) return;
    await onAddFriend(friendInput.trim());
    setFriendInput("");
    setAddingFriend(false);
  }

  const featuredNews = news.slice(0, 3);

  return (
    <div
      className="play-view-ref"
      onClick={() => {
        if (popoverOpen) setPopoverOpen(false);
        if (quickMenuOpen) setQuickMenuOpen(false);
      }}
    >
      {/* UPPER HERO ROW */}
      <div className="play-hero-row">
        <div className="play-hero-left">
          <div className="mc-wordmark-wrap" style={{ paddingLeft: 0 }}>
            <svg
              className="mc-wordmark-hero"
              viewBox="0 0 640 118"
              xmlns="http://www.w3.org/2000/svg"
              aria-label="MINECRAFT"
            >
              <defs>
                <linearGradient id="mcMetalHero" x1="0%" y1="0%" x2="0%" y2="100%">
                  <stop offset="0%" stopColor="#eceef5" />
                  <stop offset="30%" stopColor="#c0c5d2" />
                  <stop offset="70%" stopColor="#818594" />
                  <stop offset="100%" stopColor="#585c67" />
                </linearGradient>
                <linearGradient id="mcEdgeHero" x1="0%" y1="0%" x2="0%" y2="100%">
                  <stop offset="0%" stopColor="#353842" />
                  <stop offset="100%" stopColor="#14161c" />
                </linearGradient>
                <linearGradient id="mcShimmerHero" x1="-30%" y1="0%" x2="130%" y2="0%">
                  <stop offset="0%" stopColor="rgba(255,255,255,0)" />
                  <stop offset="45%" stopColor="rgba(255,255,255,0)" />
                  <stop offset="50%" stopColor="rgba(235,232,255,0.45)" />
                  <stop offset="55%" stopColor="rgba(255,255,255,0)" />
                  <stop offset="100%" stopColor="rgba(255,255,255,0)" />
                  <animateTransform
                    attributeName="gradientTransform"
                    type="translate"
                    from="-1.2 0"
                    to="1.2 0"
                    dur="6.5s"
                    repeatCount="indefinite"
                  />
                </linearGradient>
              </defs>

              <g transform="translate(0, 8)" fill="url(#mcEdgeHero)">
                <path d="M18 14h20l14 24 14-24h20v78H66V48L52 70 38 48v44H18V14z" />
                <path d="M98 14h42v16h-11v46h11v16H98V76h11V30H98V14z" />
                <path d="M152 14h20l26 42V14h20v78h-20l-26-42v42h-20V14z" />
                <path d="M230 14h52v17h-32v14h26v16h-26v14h32v17h-52V14z" />
                <path d="M294 14h54v18h-34v42h34v18h-54V14z" />
                <path d="M360 14h46l10 10v24l-9 9 12 35h-22l-10-30h-7v30h-20V14z" />
                <path d="M428 14h56v78h-20V68h-16v24h-20V14z" />
                <path d="M496 14h52v18h-32v14h25v17h-25v29h-20V14z" />
                <path d="M556 14h64v18h-22v60h-20V32h-22V14z" />
              </g>
              <g fill="url(#mcMetalHero)" stroke="#e4e6ee" strokeWidth="1.2">
                <path d="M18 14h20l14 24 14-24h20v78H66V48L52 70 38 48v44H18V14z" />
                <path d="M98 14h42v16h-11v46h11v16H98V76h11V30H98V14z" />
                <path d="M152 14h20l26 42V14h20v78h-20l-26-42v42h-20V14z" />
                <path d="M230 14h52v17h-32v14h26v16h-26v14h32v17h-52V14z" />
                <path d="M294 14h54v18h-34v42h34v18h-54V14z" />
                <path d="M360 14h46l10 10v24l-9 9 12 35h-22l-10-30h-7v30h-20V14z" />
                <path d="M428 14h56v78h-20V68h-16v24h-20V14z" />
                <path d="M496 14h52v18h-32v14h25v17h-25v29h-20V14z" />
                <path d="M556 14h64v18h-22v60h-20V32h-22V14z" />
              </g>
              <g fill="url(#mcShimmerHero)" pointerEvents="none">
                <path d="M18 14h20l14 24 14-24h20v78H66V48L52 70 38 48v44H18V14z" />
                <path d="M98 14h42v16h-11v46h11v16H98V76h11V30H98V14z" />
                <path d="M152 14h20l26 42V14h20v78h-20l-26-42v42h-20V14z" />
                <path d="M230 14h52v17h-32v14h26v16h-26v14h32v17h-52V14z" />
                <path d="M294 14h54v18h-34v42h34v18h-54V14z" />
                <path d="M360 14h46l10 10v24l-9 9 12 35h-22l-10-30h-7v30h-20V14z" />
                <path d="M428 14h56v78h-20V68h-16v24h-20V14z" />
                <path d="M496 14h52v18h-32v14h25v17h-25v29h-20V14z" />
                <path d="M556 14h64v18h-22v60h-20V32h-22V14z" />
              </g>
              <rect x="380" y="30" width="16" height="16" fill="#090a10" />
              <g fill="#0b0c12">
                <rect x="441" y="27" width="10" height="10" />
                <rect x="461" y="27" width="10" height="10" />
                <rect x="451" y="37" width="10" height="9" />
                <rect x="446" y="42" width="20" height="11" />
                <rect x="446" y="51" width="6" height="7" />
                <rect x="460" y="51" width="6" height="7" />
              </g>
            </svg>
          </div>

          <h1 className="hero-version-title">
            {selectedInstance
              ? `${selectedInstance.mc_version} ${formatLoaderLabel(selectedInstance.loader)}`
              : "Minecraft"}
          </h1>
          <div className="hero-version-sub">
            VoidCraft • {selectedInstance?.name ?? "Nenhuma instância"}
            {selectedInstance?.auto_mods_enabled ? " • Auto-Mod ON" : ""}
          </div>

          <div className="hero-actions-row">
            <button
              type="button"
              className="play-button-violet"
              disabled={launching || !selectedInstance}
              onClick={onLaunch}
            >
              <span>{launching ? "Syncing..." : "Play"}</span>
              <Play size={14} strokeWidth={1.9} />
            </button>

            <div style={{ position: "relative" }} onClick={(e) => e.stopPropagation()}>
              <button
                type="button"
                className="hero-quick-btn"
                title="Opções rápidas da instância"
                onClick={() => setQuickMenuOpen((o) => !o)}
              >
                <SlidersHorizontal size={16} strokeWidth={1.7} />
              </button>

              {quickMenuOpen && (
                <div className="quick-menu-popover">
                  <button
                    type="button"
                    className="popover-item"
                    onClick={() => {
                      setQuickMenuOpen(false);
                      onGoToMods();
                    }}
                  >
                    <span style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                      <Package size={13} color="#c084fc" /> Baixar Mods (Modrinth / CurseForge)
                    </span>
                  </button>
                  <button
                    type="button"
                    className="popover-item"
                    onClick={() => {
                      setQuickMenuOpen(false);
                      onSyncNow();
                    }}
                  >
                    <span style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                      <RefreshCw size={13} color="#c084fc" /> Sincronizar Auto-Mods & AI Hub
                    </span>
                  </button>
                  <button
                    type="button"
                    className="popover-item"
                    onClick={() => {
                      setQuickMenuOpen(false);
                      onOpenInstanceFolder();
                    }}
                  >
                    <span style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                      <Folder size={13} /> Abrir Pasta da Instância
                    </span>
                  </button>
                  <button
                    type="button"
                    className="popover-item"
                    onClick={() => {
                      setQuickMenuOpen(false);
                      onGoToSettings();
                    }}
                  >
                    <span style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                      <SlidersHorizontal size={13} /> Memória RAM & Settings
                    </span>
                  </button>
                </div>
              )}
            </div>
          </div>

          {(launching || progress || errorMsg) && (
            <div className="launch-progress-box" style={{ marginTop: "10px" }}>
              {progress && (
                <>
                  <div
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      fontSize: "11px",
                      color: "rgba(255,255,255,0.9)",
                    }}
                  >
                    <span>{progress.message}</span>
                    <span>{Math.round(progress.progress)}%</span>
                  </div>
                  <div className="progress-track">
                    <div
                      className="progress-fill"
                      style={{
                        width: `${Math.min(100, Math.max(0, progress.progress))}%`,
                      }}
                    />
                  </div>
                </>
              )}
              {errorMsg && (
                <div style={{ fontSize: "11px", color: "#fca5a5", lineHeight: 1.45 }}>
                  {errorMsg}
                </div>
              )}
              {logs.length > 0 && (
                <div style={{ display: "flex", justifyContent: "flex-end" }}>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => setShowLogs((s) => !s)}
                  >
                    <Terminal size={12} />
                    {showLogs ? "Ocultar Console" : `Console (${logs.length})`}
                  </button>
                </div>
              )}
            </div>
          )}

          {showLogs && logs.length > 0 && (
            <div
              className="glass-card"
              style={{
                width: "480px",
                maxWidth: "85vw",
                maxHeight: "120px",
                overflowY: "auto",
                padding: "8px 10px",
                marginTop: "6px",
                fontSize: "10px",
                lineHeight: 1.4,
              }}
            >
              {logs.slice(-50).map((line, idx) => (
                <div key={idx} style={{ wordBreak: "break-word" }}>
                  {line}
                </div>
              ))}
            </div>
          )}
        </div>

        {/* FRIENDS WIDGET (Right side) */}
        <aside className="friends-card">
          <div className="friends-header">
            <span className="friends-title">Friends</span>
            <button
              type="button"
              className="link-subtle-btn"
              onClick={() => setAllFriendsOpen(true)}
            >
              View all <ArrowRight size={12} />
            </button>
          </div>

          <div className="friends-list">
            {friends.length === 0 ? (
              <div className="friends-empty">
                Adicione os nicks do seu grupo para acompanhar o squad.
              </div>
            ) : (
              friends.slice(0, 4).map((f) => (
                <div key={f.id} className="friend-row">
                  <div style={{ display: "flex", alignItems: "center", gap: "9px", minWidth: 0 }}>
                    <img
                      src={`https://mc-heads.net/avatar/${encodeURIComponent(f.username)}/28`}
                      alt={f.username}
                      className="friend-avatar"
                    />
                    <span className="status-dot" style={{ width: 6, height: 6 }} />
                    <span className="friend-name">{f.username}</span>
                  </div>
                  <button
                    type="button"
                    className="friend-remove-btn"
                    title="Remover amigo"
                    onClick={() => onRemoveFriend(f.id)}
                  >
                    <Trash2 size={11} />
                  </button>
                </div>
              ))
            )}
          </div>

          {addingFriend ? (
            <form onSubmit={handleFriendSubmit} style={{ display: "flex", gap: "6px", marginTop: "8px" }}>
              <input
                className="input"
                style={{ padding: "6px 8px", fontSize: "11px" }}
                value={friendInput}
                onChange={(e) => setFriendInput(e.target.value)}
                placeholder="Nick do Minecraft..."
                autoFocus
              />
              <button type="submit" className="btn btn-sm btn-primary">
                Ok
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => setAddingFriend(false)}
              >
                <X size={11} />
              </button>
            </form>
          ) : (
            <button
              type="button"
              className="add-friend-btn"
              onClick={() => setAddingFriend(true)}
            >
              <UserPlus size={13} /> Add Friend
            </button>
          )}
        </aside>
      </div>

      {/* LOWER ROW: LATEST NEWS (OFFICIAL MOJANG) + WARDROBE/COSMÉTICOS */}
      <section className="latest-section">
        <div className="latest-header">
          <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
            <span className="latest-icon-box">
              <Newspaper size={12} color="#e9d5ff" />
            </span>
            <span style={{ fontSize: "13px", fontWeight: 600 }}>Latest News</span>
          </div>
          <button
            type="button"
            className="link-subtle-btn"
            onClick={() => setAllNewsOpen(true)}
          >
            View all <ArrowRight size={12} />
          </button>
        </div>

        <div className="cards-4-grid">
          {newsLoading && featuredNews.length === 0
            ? [0, 1, 2].map((i) => (
                <div key={i} className="news-card skeleton" />
              ))
            : featuredNews.map((item, idx) => (
                <div
                  key={item.id}
                  className={`news-card ${idx === 0 ? "featured" : ""}`}
                  onClick={() => openNewsDetail(item)}
                >
                  {item.image_url && (
                    <img
                      src={item.image_url}
                      alt={item.title}
                      className="news-card-bg"
                    />
                  )}
                  <div className="news-card-scrim" />
                  <span className="news-pill">News</span>
                  <div className="news-card-bottom">
                    <div>
                      <div className="news-card-title">
                        {item.version ? `Minecraft ${item.version}` : item.title}
                      </div>
                      <div className="news-card-sub">
                        {item.short_text || item.title}
                      </div>
                    </div>
                    <ExternalLink size={14} className="news-ext-icon" />
                  </div>
                </div>
              ))}

          {/* Slot 4: Skins & Cosméticos Wardrobe Card (replacing Marketplace) */}
          <div className="wardrobe-card" onClick={onGoToSkins}>
            <div className="wardrobe-cube-wrap">
              <svg
                width="46"
                height="46"
                viewBox="0 0 48 48"
                fill="none"
                xmlns="http://www.w3.org/2000/svg"
              >
                <defs>
                  <linearGradient id="cubeTop" x1="0" y1="0" x2="1" y2="1">
                    <stop offset="0%" stopColor="#e9d5ff" />
                    <stop offset="100%" stopColor="#a855f7" />
                  </linearGradient>
                  <linearGradient id="cubeLeft" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stopColor="#9333ea" />
                    <stop offset="100%" stopColor="#581c87" />
                  </linearGradient>
                  <linearGradient id="cubeRight" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stopColor="#c084fc" />
                    <stop offset="100%" stopColor="#6b21a8" />
                  </linearGradient>
                </defs>
                <polygon points="24,4 42,14 24,24 6,14" fill="url(#cubeTop)" stroke="#f3e8ff" strokeWidth="1" />
                <polygon points="6,14 24,24 24,44 6,34" fill="url(#cubeLeft)" stroke="#d8b4fe" strokeWidth="0.9" />
                <polygon points="42,14 24,24 24,44 42,34" fill="url(#cubeRight)" stroke="#e9d5ff" strokeWidth="0.9" />
              </svg>
            </div>
            <div className="wardrobe-title">Skins & Cosméticos</div>
            <div className="wardrobe-sub">Capas, visual & mod futuro</div>
            <button type="button" className="wardrobe-btn">
              <Sparkles size={12} /> Abrir Wardrobe <ExternalLink size={11} />
            </button>
          </div>
        </div>
      </section>

      {/* BOTTOM FOOTER */}
      <div className="play-footer">
        <div style={{ position: "relative" }} onClick={(e) => e.stopPropagation()}>
          {popoverOpen && (
            <div className="version-popover">
              {instances.map((inst) => (
                <button
                  key={inst.id}
                  type="button"
                  className={`popover-item ${
                    selectedInstance?.id === inst.id ? "active" : ""
                  }`}
                  onClick={() => {
                    onSelectInstance(inst.id);
                    setPopoverOpen(false);
                  }}
                >
                  <div>
                    <div style={{ fontWeight: 500 }}>{inst.name}</div>
                    <div style={{ fontSize: "10px", color: "var(--text-muted)" }}>
                      {inst.mc_version} • {inst.loader}
                    </div>
                  </div>
                  {inst.auto_mods_enabled && (
                    <span className="badge lavender">Auto-Mod</span>
                  )}
                </button>
              ))}
              <div
                style={{
                  borderTop: "1px solid var(--border-subtle)",
                  marginTop: "6px",
                  paddingTop: "6px",
                }}
              >
                <button
                  type="button"
                  className="popover-item"
                  onClick={() => {
                    setPopoverOpen(false);
                    onOpenNewVersionModal();
                  }}
                >
                  <span style={{ display: "flex", alignItems: "center", gap: "7px" }}>
                    <Plus size={13} /> Nova Versão (Auto-Mod)
                  </span>
                </button>
              </div>
            </div>
          )}

          <button
            type="button"
            className="version-trigger"
            onClick={() => setPopoverOpen((o) => !o)}
          >
            <span
              className={`status-dot ${
                account || launchMode !== "direct" ? "" : "offline"
              }`}
            />
            <div>
              <div className="version-label-title">
                <span>{selectedInstance?.name ?? "Selecionar Versão"}</span>
                <ChevronDown size={13} strokeWidth={1.7} />
              </div>
              <div className="version-label-sub">
                {selectedInstance
                  ? `${selectedInstance.mc_version} • ${selectedInstance.loader}`
                  : "Sem instância"}
              </div>
            </div>
          </button>
        </div>

        <div className="play-bottom-right-inline">
          <button
            type="button"
            className="icon-action-btn"
            title="Sincronizar Auto-Mods (Modrinth + AI Hub)"
            onClick={onSyncNow}
            disabled={launching || !selectedInstance}
          >
            <RefreshCw size={15} strokeWidth={1.6} className={launching ? "spin" : ""} />
          </button>
          <button
            type="button"
            className="icon-action-btn"
            title="Abrir pasta da instância"
            onClick={onOpenInstanceFolder}
            disabled={!selectedInstance}
          >
            <Folder size={16} strokeWidth={1.5} />
          </button>
          <div className="vertical-sep" />
          <button
            type="button"
            className="icon-action-btn"
            title={
              account
                ? `Conta conectada: ${account.username}`
                : webLoggingIn
                ? "Clique para cancelar login no navegador"
                : "Entrar com Microsoft (Abre no Navegador)"
            }
            onClick={() => (account ? onGoToSkins() : onQuickWebLogin())}
          >
            {account ? (
              <>
                <UserCheck size={15} color="#4ade80" />
                <span>{account.username}</span>
              </>
            ) : (
              <>
                <ExternalLink size={15} strokeWidth={1.5} />
                <span>{webLoggingIn ? "Cancelar login" : "Entrar"}</span>
              </>
            )}
          </button>
        </div>
      </div>

      {/* PATCH NOTE DETAIL MODAL */}
      {selectedNews && (
        <div className="modal-backdrop" onClick={() => setSelectedNews(null)}>
          <div
            className="modal-card"
            style={{ maxWidth: "680px" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="glass-card-header">
              <div>
                <span className="badge lavender" style={{ marginBottom: "6px" }}>
                  Oficial Mojang • {selectedNews.version || "Release"}
                </span>
                <h3 className="section-title" style={{ fontSize: "16px" }}>
                  {patchDetail?.title || selectedNews.title}
                </h3>
              </div>
              <button
                type="button"
                className="win-btn"
                onClick={() => setSelectedNews(null)}
              >
                <X size={15} />
              </button>
            </div>

            {(patchDetail?.image_url || selectedNews.image_url) && (
              <img
                src={patchDetail?.image_url || selectedNews.image_url}
                alt={selectedNews.title}
                style={{
                  width: "100%",
                  height: "210px",
                  objectFit: "cover",
                  borderRadius: "4px",
                  border: "1px solid var(--border-subtle)",
                  marginBottom: "14px",
                }}
              />
            )}

            {detailLoading ? (
              <div style={{ fontSize: "12px", color: "var(--text-muted)", padding: "12px 0" }}>
                Carregando notas oficiais da Mojang...
              </div>
            ) : patchDetail?.body_html ? (
              <div
                className="patch-body-html"
                dangerouslySetInnerHTML={{
                  __html: sanitizePatchHtml(patchDetail.body_html),
                }}
              />
            ) : (
              <p style={{ fontSize: "12px", color: "var(--text-muted)", lineHeight: 1.6 }}>
                {selectedNews.short_text}
              </p>
            )}

            <div style={{ display: "flex", justifyContent: "flex-end", gap: "8px", marginTop: "14px" }}>
              <button
                type="button"
                className="btn"
                onClick={() => openUrl(selectedNews.read_more_url)}
              >
                <ExternalLink size={12} /> Abrir minecraft.net
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => setSelectedNews(null)}
              >
                Fechar
              </button>
            </div>
          </div>
        </div>
      )}

      {/* ALL NEWS MODAL */}
      {allNewsOpen && (
        <div className="modal-backdrop" onClick={() => setAllNewsOpen(false)}>
          <div
            className="modal-card"
            style={{ maxWidth: "740px" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="glass-card-header">
              <div>
                <h3 className="section-title">Todas as Atualizações Oficiais (Mojang)</h3>
                <p className="section-sub">
                  Clique em qualquer versão para ver as notas completas da atualização.
                </p>
              </div>
              <button
                type="button"
                className="win-btn"
                onClick={() => setAllNewsOpen(false)}
              >
                <X size={15} />
              </button>
            </div>

            <div style={{ display: "flex", flexDirection: "column", gap: "10px" }}>
              {news.map((item) => (
                <div
                  key={item.id}
                  className="row-item"
                  style={{ cursor: "pointer" }}
                  onClick={() => {
                    setAllNewsOpen(false);
                    openNewsDetail(item);
                  }}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: "12px" }}>
                    {item.image_url && (
                      <img
                        src={item.image_url}
                        alt=""
                        style={{
                          width: 72,
                          height: 46,
                          objectFit: "cover",
                          borderRadius: 3,
                        }}
                      />
                    )}
                    <div>
                      <div style={{ fontSize: "12.5px", fontWeight: 600 }}>{item.title}</div>
                      <div
                        style={{
                          fontSize: "10.5px",
                          color: "var(--text-muted)",
                          marginTop: "3px",
                          maxWidth: "460px",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {item.short_text}
                      </div>
                    </div>
                  </div>
                  <span className="badge lavender">{item.version || item.release_type}</span>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {/* ALL FRIENDS MODAL */}
      {allFriendsOpen && (
        <div className="modal-backdrop" onClick={() => setAllFriendsOpen(false)}>
          <div className="modal-card" onClick={(e) => e.stopPropagation()}>
            <div className="glass-card-header">
              <div>
                <h3 className="section-title">Squad / Amigos ({friends.length})</h3>
                <p className="section-sub">
                  Nicks salvos para jogar juntos no seu servidor privado.
                </p>
              </div>
              <button
                type="button"
                className="win-btn"
                onClick={() => setAllFriendsOpen(false)}
              >
                <X size={15} />
              </button>
            </div>

            <form
              onSubmit={handleFriendSubmit}
              style={{ display: "flex", gap: "8px", marginBottom: "12px" }}
            >
              <input
                className="input"
                value={friendInput}
                onChange={(e) => setFriendInput(e.target.value)}
                placeholder="Digite o nick do Minecraft..."
              />
              <button type="submit" className="btn btn-primary">
                <UserPlus size={13} /> Adicionar
              </button>
            </form>

            {friends.length === 0 ? (
              <div style={{ fontSize: "11.5px", color: "var(--text-muted)" }}>
                Nenhum amigo adicionado ainda.
              </div>
            ) : (
              friends.map((f) => (
                <div key={f.id} className="row-item">
                  <div style={{ display: "flex", alignItems: "center", gap: "10px" }}>
                    <img
                      src={`https://mc-heads.net/avatar/${encodeURIComponent(f.username)}/32`}
                      alt={f.username}
                      className="friend-avatar"
                    />
                    <span className="status-dot" />
                    <span style={{ fontSize: "12.5px", fontWeight: 600 }}>{f.username}</span>
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm btn-danger"
                    onClick={() => onRemoveFriend(f.id)}
                  >
                    <Trash2 size={12} />
                  </button>
                </div>
              ))
            )}
          </div>
        </div>
      )}
    </div>
  );
}
