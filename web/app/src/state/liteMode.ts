import { useSyncExternalStore } from 'react';
import { create } from 'zustand';

const KEY = 'platocord:lite-mode';

function load(): boolean {
  try {
    return localStorage.getItem(KEY) === '1';
  } catch {
    return false;
  }
}

function applyLiteClass(lite: boolean) {
  if (typeof document !== 'undefined') {
    document.documentElement.classList.toggle('lite', lite);
  }
}

interface LiteModeState {
  lite: boolean;
  setLite: (on: boolean) => void;
}

export const useLiteMode = create<LiteModeState>()((set) => ({
  lite: load(),
  setLite: (lite) => {
    set({ lite });
    applyLiteClass(lite);
    try {
      localStorage.setItem(KEY, lite ? '1' : '0');
    } catch {
      // Storage blocked: keep in-memory state for this visit.
    }
  },
}));

applyLiteClass(useLiteMode.getState().lite);

const reducedMotion = typeof matchMedia === 'function' ? matchMedia('(prefers-reduced-motion: reduce)') : null;

export function useReducedMotionOrLite(): boolean {
  const lite = useLiteMode((s) => s.lite);
  const reduced = useSyncExternalStore(
    (onChange) => {
      reducedMotion?.addEventListener('change', onChange);
      return () => reducedMotion?.removeEventListener('change', onChange);
    },
    () => reducedMotion?.matches ?? false,
  );
  return lite || reduced;
}

if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
  const syncFromShell = () => {
    const internals = (
      window as unknown as {
        __TAURI_INTERNALS__?: { invoke: <T>(cmd: string) => Promise<T> };
      }
    ).__TAURI_INTERNALS__;
    void internals
      ?.invoke<{ liteMode?: boolean }>('desktop_prefs_get')
      .then((dto) => {
        if (typeof dto?.liteMode === 'boolean' && dto.liteMode !== useLiteMode.getState().lite) {
          useLiteMode.getState().setLite(dto.liteMode);
        }
      })
      .catch(() => {});
  };
  syncFromShell();
  window.addEventListener('platocord:desktop-prefs-changed', syncFromShell);
}
