import type { Window as TauriWindow } from '@tauri-apps/api/window';
import type { Update } from '@tauri-apps/plugin-updater';

type TauriApi = {
  version: string;
  markTitleBarOverlay: (isOverlay: boolean, isMobile?: boolean) => Promise<void>;
  setNotificationsCount: (amount: number, isMuted?: boolean) => Promise<void>;
  openNewWindow: (url: string) => Promise<void>;
  relaunch: () => Promise<void>;
  checkUpdate: () => Promise<Update | null>;
  getCurrentWindow: () => Promise<TauriWindow>;
  setWindowTitle: (title: string) => Promise<void>;
  takePendingDeepLinks: () => Promise<string[]>;
};

declare global {
  interface Window {
    tauri: TauriApi;
    MorowAndroid?: {
      setIcon: (iconId: string) => string;
      getIcon: () => string;
      getSafeAreaInsets?: () => string;
      setSystemBarAppearance?: (isDark: boolean) => string;
    };
    morowApplySafeAreaInsets?: (top: number, right: number, bottom: number, left: number) => void;
  }
}

export {};
