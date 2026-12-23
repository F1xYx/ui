import { create } from "zustand";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  api,
  parseConn,
  type ConnState,
  type MediaSession,
  type NowPlaying,
  type NotifItem,
  type NotifState,
  type Stats,
} from "../lib/api";

interface UIStore {
  open: boolean;
  np: NowPlaying | null;
  /** Момент получения np (для плавной интерполяции позиции). */
  npAt: number;
  sessions: MediaSession[];
  notifs: NotifItem[];
  notifSupported: boolean;
  dnd: boolean;
  volume: number;
  muted: boolean;
  brightness: number;
  brightnessSupported: boolean;
  night: boolean;
  stats: Stats | null;
  conn: ConnState;
  init: () => Promise<void>;
  refresh: () => Promise<void>;
  volumeLocal: (v: number) => void;
  brightnessLocal: (v: number) => void;
}

const unlisteners: UnlistenFn[] = [];

export const useUI = create<UIStore>((set, get) => ({
  open: false,
  np: null,
  npAt: 0,
  sessions: [],
  notifs: [],
  notifSupported: true,
  dnd: false,
  volume: 0.5,
  muted: false,
  brightness: 0.7,
  brightnessSupported: true,
  night: false,
  stats: null,
  conn: {
    wifi: false,
    bluetooth: false,
    hotspot: false,
    airplane: false,
    wifi_name: "",
    bt_count: 0,
    hotspot_clients: 0,
    errors: {},
  },

  init: async () => {
    if (unlisteners.length > 0) return;
    unlisteners.push(
      await listen<boolean>("overlay://visibility", (e) => {
        set({ open: e.payload });
        if (e.payload) get().refresh();
      }),
    );
    unlisteners.push(
      await listen<NowPlaying | null>("media://now-playing", (e) => {
        set({ np: e.payload, npAt: Date.now() / 1000 });
      }),
    );
    unlisteners.push(
      await listen<MediaSession[]>("media://sessions", (e) => {
        set({ sessions: e.payload });
      }),
    );
    unlisteners.push(
      await listen<NotifState>("notifications://updated", (e) => {
        set({
          notifs: e.payload.items,
          dnd: e.payload.dnd,
          notifSupported: e.payload.supported,
        });
      }),
    );
    unlisteners.push(
      await listen<Stats>("system://stats", (e) => {
        set({ stats: e.payload });
      }),
    );
    unlisteners.push(
      await listen<{ volume: number; muted: boolean }>("system://volume", (e) => {
        set({ volume: e.payload.volume, muted: e.payload.muted });
      }),
    );
    unlisteners.push(
      await listen<number>("system://brightness", (e) => {
        set({ brightness: e.payload, brightnessSupported: true });
      }),
    );
    unlisteners.push(
      await listen<boolean>("system://night", (e) => {
        set({ night: e.payload });
      }),
    );
  },

  refresh: async () => {
    const [vol, bri, notifs, conn, night, sessions] = await Promise.all([
      api.volumeGet().catch(() => null),
      api.brightnessGet().catch(() => null),
      api.notificationsGet().catch(() => null),
      api.connStatus().catch(() => null),
      api.nightGet().catch(() => null),
      api.mediaSessions().catch(() => [] as MediaSession[]),
    ]);
    if (vol) set({ volume: vol.volume, muted: vol.muted });
    if (typeof bri === "number") {
      set({ brightness: bri, brightnessSupported: true });
    } else {
      set({ brightnessSupported: false });
    }
    if (notifs) {
      set({
        notifs: notifs.items,
        dnd: notifs.dnd,
        notifSupported: notifs.supported,
      });
    }
    if (conn) set({ conn: parseConn(conn) });
    if (typeof night === "boolean") set({ night });
    if (sessions && sessions.length) set({ sessions });
  },

  volumeLocal: (v) => set({ volume: v }),
  brightnessLocal: (v) => set({ brightness: v }),
}));
