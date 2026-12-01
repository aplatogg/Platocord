import { create } from 'zustand';
import type { ModelDownloadProgress } from '@/playback/automix/analysis/models';

interface AutomixDownloadState {
  progress: ModelDownloadProgress | null;
  setProgress: (progress: ModelDownloadProgress | null) => void;
}

export const useAutomixDownload = create<AutomixDownloadState>()((set) => ({
  progress: null,
  setProgress: (progress) => set({ progress }),
}));
