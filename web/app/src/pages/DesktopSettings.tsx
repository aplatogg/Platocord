import { Bug, Minimize2, Pin, Power, Zap } from 'lucide-react';
import { useEffect, useState } from 'react';
import { SiDiscord } from 'react-icons/si';
import { useLiteMode } from '@/state/liteMode';
import { ButtonRow, Group, Toggle } from './SettingsRows';

interface DesktopPrefs {
  closeToTray: boolean;
  discordRpc: boolean;
  alwaysOnTop: boolean;
  autostart: boolean;
  liteMode: boolean;
}

const DEFAULT_PREFS: DesktopPrefs = {
  closeToTray: true,
  discordRpc: true,
  alwaysOnTop: false,
  autostart: false,
  liteMode: false,
};

interface TauriInternals {
  invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
}

function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const internals = (window as unknown as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__;
  if (!internals?.invoke) {
    return Promise.reject(new Error('Tauri runtime unavailable'));
  }
  return internals.invoke<T>(cmd, args);
}

export function isDesktopApp(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function DesktopSettings() {
  const [prefs, setPrefs] = useState<DesktopPrefs>(DEFAULT_PREFS);

  useEffect(() => {
    if (!isDesktopApp()) return;
    let active = true;
    const refresh = () => {
      void tauriInvoke<DesktopPrefs>('desktop_prefs_get')
        .then((next) => {
          if (active) setPrefs(next);
        })
        .catch(() => {});
    };
    refresh();
    window.addEventListener('platocord:desktop-prefs-changed', refresh);
    return () => {
      active = false;
      window.removeEventListener('platocord:desktop-prefs-changed', refresh);
    };
  }, []);

  const updatePref = (key: keyof DesktopPrefs, value: boolean) => {
    setPrefs((prev) => ({ ...prev, [key]: value }));
    if (key === 'liteMode') {
      useLiteMode.getState().setLite(value);
    }
    void tauriInvoke<DesktopPrefs>('desktop_prefs_set', { patch: { [key]: value } })
      .then((next) => {
        setPrefs(next);
        useLiteMode.getState().setLite(next.liteMode);
      })
      .catch(() => {});
  };

  return (
    <>
      <Group header="Windows Shell">
        <Toggle
          icon={Zap}
          label="Lite Mode"
          detail="Disable mesh gradients, motion artwork, video playback, and blur effects to lower CPU, GPU, and RAM usage."
          keywords={['lite', 'performance', 'cpu', 'ram', 'gpu', 'blur', 'video', 'mesh', 'motion', 'desktop']}
          checked={prefs.liteMode}
          onChange={(checked) => updatePref('liteMode', checked)}
        />
        <Toggle
          icon={Minimize2}
          label="Close to Tray"
          detail="Keep Platocord running in the system tray when closing the window."
          keywords={['tray', 'minimize', 'close', 'background', 'desktop']}
          checked={prefs.closeToTray}
          onChange={(checked) => updatePref('closeToTray', checked)}
        />
        <Toggle
          icon={SiDiscord}
          label="Discord Rich Presence"
          detail="Show your currently playing track on Discord Desktop via local IPC."
          keywords={['discord', 'rpc', 'presence', 'status', 'desktop']}
          checked={prefs.discordRpc}
          onChange={(checked) => updatePref('discordRpc', checked)}
        />
        <Toggle
          icon={Pin}
          label="Pin on Top"
          detail="Keep the Platocord window above other windows."
          keywords={['pin', 'top', 'always on top', 'float', 'desktop']}
          checked={prefs.alwaysOnTop}
          onChange={(checked) => updatePref('alwaysOnTop', checked)}
        />
        <Toggle
          icon={Power}
          label="Start with Windows"
          detail="Launch Platocord minimized to the system tray when signing in."
          keywords={['startup', 'autostart', 'windows', 'boot', 'minimized', 'desktop']}
          checked={prefs.autostart}
          onChange={(checked) => updatePref('autostart', checked)}
        />
      </Group>
      <Group header="Support">
        <ButtonRow
          icon={Bug}
          title="Report a Bug"
          detail="Open a GitHub issue prefilled with your Platocord version, Windows version, and log file path."
          keywords={['bug', 'issue', 'report', 'log', 'github', 'support', 'feedback']}
          onClick={() => {
            void tauriInvoke<boolean>('open_bug_report_cmd').catch(() => {});
          }}
        />
      </Group>
    </>
  );
}
