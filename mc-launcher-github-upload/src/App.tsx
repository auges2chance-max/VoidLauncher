import { useEffect, useState } from "react";
import { api, onGameExited, onGameLog, onLaunchProgress } from "./api";
import { CosmicCanvas } from "./components/CosmicCanvas";
import { InstallationsView, NewVersionModal } from "./components/InstallationsView";
import { ModsView } from "./components/ModsView";
import { PlayView } from "./components/PlayView";
import { SettingsView } from "./components/SettingsView";
import { SkinsView } from "./components/SkinsView";
import { NavTab, TopBar } from "./components/TopBar";
import type {
  AiManifest,
  AppConfig,
  FriendEntry,
  Instance,
  LaunchProgressEvent,
  MicrosoftAccount,
  ModSyncResult,
} from "./types";

export function App() {
  const [activeTab, setActiveTab] = useState<NavTab>("play");
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [account, setAccount] = useState<MicrosoftAccount | null>(null);
  const [instances, setInstances] = useState<Instance[]>([]);
  const [manifest, setManifest] = useState<AiManifest | null>(null);
  const [friends, setFriends] = useState<FriendEntry[]>([]);
  const [notifications, setNotifications] = useState<string[]>([]);
  const [focusFriendsTick, setFocusFriendsTick] = useState(0);

  const [launching, setLaunching] = useState(false);
  const [webLoggingIn, setWebLoggingIn] = useState(false);
  const [progress, setProgress] = useState<LaunchProgressEvent | null>(null);
  const [logs, setLogs] = useState<string[]>([]);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [lastSyncSummary, setLastSyncSummary] = useState<ModSyncResult | null>(null);
  const [newVersionOpen, setNewVersionOpen] = useState(false);

  async function loadAll() {
    try {
      const [cfg, acc, insts, man, fr] = await Promise.all([
        api.getConfig(),
        api.getAccount(),
        api.listInstances(),
        api.getAiManifest(),
        api.listFriends(),
      ]);
      setConfig(cfg);
      setAccount(acc);
      setInstances(insts);
      setManifest(man);
      setFriends(fr);
    } catch (err) {
      setErrorMsg(String(err));
    }
  }

  useEffect(() => {
    loadAll();

    let unProgress: (() => void) | null = null;
    let unLog: (() => void) | null = null;
    let unExit: (() => void) | null = null;

    onLaunchProgress((ev) => {
      setProgress(ev);
      if (ev.stage === "running") {
        setLaunching(false);
      }
    }).then((fn) => {
      unProgress = fn;
    });

    onGameLog((line) => {
      setLogs((prev) => [...prev.slice(-240), line]);
    }).then((fn) => {
      unLog = fn;
    });

    onGameExited((code) => {
      setLaunching(false);
      setLogs((prev) => [...prev, `[Launcher] Minecraft encerrado (código ${code}).`]);
    }).then((fn) => {
      unExit = fn;
    });

    return () => {
      unProgress?.();
      unLog?.();
      unExit?.();
    };
  }, []);

  const selectedInstance =
    instances.find((i) => i.id === config?.selected_instance_id) ??
    instances[0] ??
    null;

  async function handleSelectInstance(id: string) {
    await api.selectInstance(id);
    setConfig((c) => (c ? { ...c, selected_instance_id: id } : c));
  }

  async function handleLaunch(targetId?: string) {
    const id = targetId ?? selectedInstance?.id;
    if (!id) return;
    if (targetId && targetId !== selectedInstance?.id) {
      await handleSelectInstance(targetId);
    }
    setActiveTab("play");
    setErrorMsg(null);
    setLogs([]);
    setLaunching(true);
    setProgress({
      stage: "sync",
      message: "Preparando instância e verificando Auto-Updates...",
      progress: 2,
      detail: null,
    });

    try {
      await api.launchInstance(id);
    } catch (err) {
      setLaunching(false);
      setProgress(null);
      setErrorMsg(String(err));
    }
  }

  async function handleSyncInstance(id: string) {
    setErrorMsg(null);
    setLaunching(true);
    setProgress({
      stage: "sync",
      message: "Sincronizando Modrinth e AI Mod Hub...",
      progress: 10,
      detail: null,
    });
    try {
      const res = await api.syncInstanceMods(id);
      setLastSyncSummary(res);
      setNotifications((prev) => [
        `Sync: ${res.installed.length} novo(s), ${res.updated.length} atualizado(s).`,
        ...prev.slice(0, 9),
      ]);
      setProgress({
        stage: "done",
        message: `Sync concluído (${res.installed.length} novos, ${res.updated.length} atualizados)`,
        progress: 100,
        detail: null,
      });
    } catch (err) {
      setErrorMsg(String(err));
      setProgress(null);
    } finally {
      setLaunching(false);
    }
  }

  async function handleDeleteInstance(id: string) {
    try {
      await api.deleteInstance(id);
      await loadAll();
    } catch (err) {
      setErrorMsg(String(err));
    }
  }

  async function handleAddFriend(username: string) {
    const updated = await api.addFriend(username);
    setFriends(updated);
    setNotifications((prev) => [`Amigo '${username}' adicionado ao squad.`, ...prev.slice(0, 9)]);
  }

  async function handleRemoveFriend(id: string) {
    const updated = await api.removeFriend(id);
    setFriends(updated);
  }

  async function handleQuickWebLogin() {
    if (webLoggingIn) {
      await api.cancelMicrosoftLogin();
      return;
    }
    setErrorMsg(null);
    setWebLoggingIn(true);
    try {
      const acc = await api.loginMicrosoftWeb();
      setAccount(acc);
      const updatedCfg = await api.getConfig();
      setConfig(updatedCfg);
      setNotifications((prev) => [
        `Conta Microsoft '${acc.username}' conectada com sucesso!`,
        ...prev.slice(0, 9),
      ]);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setWebLoggingIn(false);
    }
  }

  return (
    <div className="launcher-shell">
      <CosmicCanvas activeTab={activeTab} />

      <TopBar
        activeTab={activeTab}
        account={account}
        minecraftUsername={config?.minecraft_username}
        launchMode={config?.launch_mode ?? "official_launcher"}
        notifications={notifications}
        onSelectTab={setActiveTab}
        onFocusFriends={() => setFocusFriendsTick((n) => n + 1)}
      />

      <main className="main-content">
        {activeTab === "play" && (
          <PlayView
            instances={instances}
            selectedInstance={selectedInstance}
            account={account}
            launchMode={config?.launch_mode ?? "official_launcher"}
            friends={friends}
            focusFriendsTick={focusFriendsTick}
            launching={launching}
            webLoggingIn={webLoggingIn}
            progress={progress}
            logs={logs}
            errorMsg={errorMsg}
            onSelectInstance={handleSelectInstance}
            onLaunch={() => handleLaunch()}
            onOpenInstanceFolder={() =>
              selectedInstance && api.openInstanceFolder(selectedInstance.id)
            }
            onOpenNewVersionModal={() => setNewVersionOpen(true)}
            onGoToSkins={() => setActiveTab("skins")}
            onQuickWebLogin={handleQuickWebLogin}
            onGoToMods={() => setActiveTab("mods")}
            onGoToSettings={() => setActiveTab("settings")}
            onSyncNow={() =>
              selectedInstance && handleSyncInstance(selectedInstance.id)
            }
            onAddFriend={handleAddFriend}
            onRemoveFriend={handleRemoveFriend}
          />
        )}

        {activeTab === "installations" && (
          <InstallationsView
            instances={instances}
            selectedInstanceId={selectedInstance?.id ?? null}
            lastSyncSummary={lastSyncSummary}
            onSelect={handleSelectInstance}
            onPlay={(id) => handleLaunch(id)}
            onSync={handleSyncInstance}
            onDelete={handleDeleteInstance}
            onOpenFolder={(id) => api.openInstanceFolder(id)}
            onOpenCreateModal={() => setNewVersionOpen(true)}
          />
        )}

        {activeTab === "mods" && config && manifest && (
          <ModsView
            config={config}
            instances={instances}
            selectedInstance={selectedInstance}
            manifest={manifest}
            onSelectInstance={handleSelectInstance}
            onManifestSaved={(next) => setManifest(next)}
            onSyncCompleted={(res) => {
              setLastSyncSummary(res);
              setNotifications((prev) => [
                `Mods sincronizados (${res.installed.length} novos, ${res.updated.length} atualizados).`,
                ...prev.slice(0, 9),
              ]);
            }}
          />
        )}

        {activeTab === "skins" && config && (
          <SkinsView
            config={config}
            account={account}
            onAccountChanged={async (acc) => {
              setAccount(acc);
              const updatedCfg = await api.getConfig();
              setConfig(updatedCfg);
              if (acc) {
                setNotifications((prev) => [
                  `Conta Microsoft '${acc.username}' conectada com sucesso!`,
                  ...prev.slice(0, 9),
                ]);
              }
            }}
            onConfigSaved={async (next) => {
              const saved = await api.saveConfig(next);
              setConfig(saved);
            }}
          />
        )}

        {activeTab === "settings" && config && (
          <SettingsView
            config={config}
            onSaveConfig={async (next) => {
              const saved = await api.saveConfig(next);
              setConfig(saved);
              const freshManifest = await api.getAiManifest();
              setManifest(freshManifest);
            }}
          />
        )}
      </main>

      <NewVersionModal
        open={newVersionOpen}
        manifest={manifest}
        onClose={() => setNewVersionOpen(false)}
        onCreated={(inst, sync) => {
          setInstances((prev) => [...prev, inst]);
          setConfig((c) => (c ? { ...c, selected_instance_id: inst.id } : c));
          setLastSyncSummary(sync);
          setNotifications((prev) => [
            `Nova versão '${inst.name}' (${inst.mc_version}) criada com ${sync.installed.length} Auto-Mods.`,
            ...prev.slice(0, 9),
          ]);
        }}
      />
    </div>
  );
}

export default App;
