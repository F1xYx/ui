import { create } from "zustand";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { api, type Settings } from "../lib/api";
import { translate, type Lang, type StringKey } from "../lib/i18n";

interface SettingsStore {
  settings: Settings | null;
  ready: boolean;
  load: () => Promise<void>;
  set: (patch: Partial<Settings>) => void;
  t: (key: StringKey) => string;
  lang: () => Lang;
}

let unlisten: UnlistenFn | null = null;

export const useSettings = create<SettingsStore>((set, get) => ({
  settings: null,
  ready: false,
  load: async () => {
    const settings = await api.settingsGet();
    set({ settings, ready: true });
    if (!unlisten) {
      unlisten = await listen<Settings>("settings://changed", (e) => {
        set({ settings: e.payload });
      });
    }
  },
  set: (patch) => {
    const cur = get().settings;
    if (!cur) return;
    const next = { ...cur, ...patch };
    set({ settings: next });
    api.settingsSet(next).catch((e) => console.error("settings_set", e));
  },
  t: (key) => {
    const s = get().settings;
    return translate(s?.language ?? "ru", key);
  },
  lang: () => get().settings?.language ?? "ru",
}));
