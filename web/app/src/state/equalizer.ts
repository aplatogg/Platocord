import { create } from 'zustand';
import { persist } from 'zustand/middleware';

export interface EqBand {
  frequency: number;
  label: string;
  type: BiquadFilterType;
}

export const EQ_BANDS: readonly EqBand[] = [
  { frequency: 60, label: '60 Hz', type: 'lowshelf' },
  { frequency: 230, label: '230 Hz', type: 'peaking' },
  { frequency: 910, label: '910 Hz', type: 'peaking' },
  { frequency: 3600, label: '3.6 kHz', type: 'peaking' },
  { frequency: 14000, label: '14 kHz', type: 'highshelf' },
];

export type EqGains = [number, number, number, number, number];
export type EqPresetId = 'flat' | 'bass' | 'vocal' | 'treble' | 'rock' | 'custom';

export const EQ_PRESETS: Record<Exclude<EqPresetId, 'custom'>, { label: string; gains: EqGains }> = {
  flat: { label: 'Flat', gains: [0, 0, 0, 0, 0] },
  bass: { label: 'Bass Boost', gains: [6, 4, 0, -1, 0] },
  vocal: { label: 'Vocal', gains: [-2, 0, 4, 3, 1] },
  treble: { label: 'Treble', gains: [0, 0, 1, 4, 6] },
  rock: { label: 'Rock', gains: [4, 2, -1, 3, 4] },
};

function clampGain(db: number): number {
  return Math.max(-12, Math.min(12, Math.round(db * 2) / 2));
}

interface EqualizerState {
  enabled: boolean;
  preset: EqPresetId;
  gains: EqGains;
  setEnabled: (enabled: boolean) => void;
  setPreset: (preset: Exclude<EqPresetId, 'custom'>) => void;
  setBandGain: (index: number, db: number) => void;
  reset: () => void;
}

export const useEqualizer = create<EqualizerState>()(
  persist(
    (set, get) => ({
      enabled: false,
      preset: 'flat',
      gains: [...EQ_PRESETS.flat.gains] as EqGains,
      setEnabled: (enabled) => set({ enabled }),
      setPreset: (preset) => set({ enabled: true, preset, gains: [...EQ_PRESETS[preset].gains] as EqGains }),
      setBandGain: (index, db) => {
        if (index < 0 || index >= EQ_BANDS.length) return;
        const next = [...get().gains] as EqGains;
        next[index] = clampGain(db);
        set({ enabled: true, preset: 'custom', gains: next });
      },
      reset: () => set({ preset: 'flat', gains: [...EQ_PRESETS.flat.gains] as EqGains }),
    }),
    { name: 'platocord:eq', version: 1 },
  ),
);
