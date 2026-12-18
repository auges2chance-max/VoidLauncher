import { useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Bell, ChevronDown, Minus, Square, Users, X } from "lucide-react";
import type { MicrosoftAccount } from "../types";

export type NavTab = "play" | "installations" | "mods" | "skins" | "settings";

interface TopBarProps {
  activeTab: NavTab;
  account?: MicrosoftAccount | null;
  minecraftUsername?: string | null;
  launchMode?: "official_launcher" | "direct";
  notifications: string[];
  onSelectTab: (tab: NavTab) => void;
  onFocusFriends?: () => void;
}

const TABS: { id: NavTab; label: string }[] = [
  { id: "play", label: "Play" },
  { id: "installations", label: "Installations" },
  { id: "mods", label: "Mods" },
  { id: "skins", label: "Skins" },
  { id: "settings", label: "Settings" },
];

export function TopBar({
  activeTab,
  account,
  minecraftUsername,
  launchMode = "official_launcher",
  notifications,
  onSelectTab,
  onFocusFriends,
}: TopBarProps) {
  const appWindow = getCurrentWindow();
  const [notifOpen, setNotifOpen] = useState(false);

  return (
    <header className="topbar" data-tauri-drag-region>
      <div className="topbar-left" data-tauri-drag-region>
        <div
          className="brand-icon"
          title="VoidCraft Launcher"
          onClick={() => onSelectTab("play")}
        >
          <svg
            width="24"
            height="24"
            viewBox="0 0 24 24"
            fill="none"
            xmlns="http://www.w3.org/2000/svg"
          >
            <polygon points="12,2 21,6.8 12,11.6 3,6.8" fill="#63B84D" />
            <polygon points="12,2 21,6.8 16.5,9.2 7.5,4.4" fill="#7AD461" />
            <polygon points="3,6.8 12,11.6 12,21.5 3,16.7" fill="#6B4A31" />
            <polygon points="3,6.8 12,11.6 12,14.2 3,9.4" fill="#4E9B3B" />
            <polygon points="21,6.8 12,11.6 12,21.5 21,16.7" fill="#523724" />
            <polygon points="21,6.8 12,11.6 12,14.2 21,9.4" fill="#3D7E2E" />
            <rect x="6" y="13.5" width="2" height="2" fill="#553A26" />
            <rect x="15" y="15.2" width="2" height="2" fill="#3E281A" />
          </svg>
        </div>

        <nav className="nav-tabs">
          {TABS.map((t) => (
            <button
              key={t.id}
              type="button"
              className={`nav-tab ${activeTab === t.id ? "active" : ""}`}
              onClick={() => onSelectTab(t.id)}
            >
              {t.label}
            </button>
          ))}
        </nav>
      </div>

      <div className="topbar-right">
        <button
          type="button"
          className="topbar-icon-btn"
          title="Amigos"
          onClick={() => {
            onSelectTab("play");
            onFocusFriends?.();
          }}
        >
          <Users size={15} strokeWidth={1.6} />
        </button>

        <div style={{ position: "relative" }}>
          <button
            type="button"
            className="topbar-icon-btn"
            title="Notificações de Mods & Sync"
            onClick={() => setNotifOpen((o) => !o)}
          >
            <Bell size={15} strokeWidth={1.6} />
            {notifications.length > 0 && <span className="notif-dot" />}
          </button>

          {notifOpen && (
            <div className="notif-popover" onClick={(e) => e.stopPropagation()}>
              <div
                style={{
                  fontSize: "11px",
                  fontWeight: 600,
                  marginBottom: "8px",
                  color: "#ffffff",
                  display: "flex",
                  justifyContent: "space-between",
                }}
              >
                <span>Atividade Recente</span>
                <span style={{ color: "var(--text-muted)", fontWeight: 400 }}>
                  {notifications.length}
                </span>
              </div>
              {notifications.length === 0 ? (
                <div style={{ fontSize: "11px", color: "var(--text-muted)" }}>
                  Nenhuma atualização recente ainda.
                </div>
              ) : (
                notifications.slice(0, 6).map((n, idx) => (
                  <div
                    key={idx}
                    style={{
                      fontSize: "10.5px",
                      color: "rgba(235, 238, 248, 0.85)",
                      padding: "6px 0",
                      borderTop: idx > 0 ? "1px solid var(--border-subtle)" : "none",
                      lineHeight: 1.4,
                    }}
                  >
                    {n}
                  </div>
                ))
              )}
            </div>
          )}
        </div>

        <button
          type="button"
          className="topbar-avatar-btn"
          title={
            account
              ? `Conta: ${account.username} (Skins & Cosméticos)`
              : "Entrar / Skins & Cosméticos"
          }
          onClick={() => onSelectTab("skins")}
        >
          <div className="avatar-square">
            {account || minecraftUsername ? (
              <img
                src={`https://mc-heads.net/avatar/${encodeURIComponent(
                  account?.uuid || minecraftUsername || ""
                )}/24`}
                alt={account?.username || minecraftUsername || "Skin"}
                style={{ width: 22, height: 22, borderRadius: 4, imageRendering: "pixelated" }}
              />
            ) : (
              <svg width="16" height="16" viewBox="0 0 16 16" fill="none">
                <rect x="3" y="4" width="3" height="3" fill="#090a10" />
                <rect x="10" y="4" width="3" height="3" fill="#090a10" />
                <rect x="6" y="7" width="4" height="3" fill="#090a10" />
                <rect x="4" y="9" width="8" height="4" fill="#090a10" />
                <rect x="4" y="12" width="2" height="2" fill="#090a10" />
                <rect x="10" y="12" width="2" height="2" fill="#090a10" />
              </svg>
            )}
            <span
              className={`avatar-status-dot ${
                account || launchMode !== "direct" ? "" : "offline"
              }`}
            />
          </div>
          <ChevronDown size={12} strokeWidth={1.7} />
        </button>

        <div className="window-controls">
          <button
            type="button"
            className="win-btn"
            title="Minimizar"
            onClick={() => appWindow.minimize()}
          >
            <Minus size={14} strokeWidth={1.6} />
          </button>
          <button
            type="button"
            className="win-btn"
            title="Maximizar / Restaurar"
            onClick={() => appWindow.toggleMaximize()}
          >
            <Square size={11} strokeWidth={1.6} />
          </button>
          <button
            type="button"
            className="win-btn close"
            title="Fechar"
            onClick={() => appWindow.close()}
          >
            <X size={14} strokeWidth={1.6} />
          </button>
        </div>
      </div>
    </header>
  );
}
