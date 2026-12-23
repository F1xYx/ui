import { useEffect, useRef, useState } from "react";
import { api } from "../lib/api";

const MOD_ORDER = ["ctrl", "alt", "shift", "cmd"] as const;
const CAP_LABEL: Record<string, string> = {
  ctrl: "Ctrl",
  alt: "Alt",
  shift: "Shift",
  cmd: "Cmd",
};

/** «Ctrl+Shift+Space» -> [Ctrl, Shift, Space] */
export function parseCombo(combo: string): string[] {
  if (!combo) return [];
  return combo
    .toLowerCase()
    .split("+")
    .map((p) => CAP_LABEL[p] ?? keycap(p));
}

function keycap(key: string): string {
  const map: Record<string, string> = {
    space: "Space",
    enter: "Enter",
    tab: "Tab",
    escape: "Esc",
    arrowup: "↑",
    arrowdown: "↓",
    arrowleft: "←",
    arrowright: "→",
    capslock: "Caps",
    backspace: "⌫",
    home: "Home",
    end: "End",
    pageup: "PgUp",
    pagedown: "PgDn",
    insert: "Ins",
    delete: "Del",
  };
  if (map[key]) return map[key];
  if (/^f([1-9]|1[0-2])$/.test(key)) return key.toUpperCase();
  return key.length === 1 ? key.toUpperCase() : key;
}

function normalizeKey(e: KeyboardEvent): string | null {
  const code = e.code;
  if (code.startsWith("Key")) return code.slice(3).toLowerCase();
  if (code.startsWith("Digit")) return code.slice(5);
  if (code.startsWith("Numpad")) return `num${code.slice(6).toLowerCase()}`;
  const named: Record<string, string> = {
    Space: "space",
    Enter: "enter",
    Tab: "tab",
    ArrowUp: "arrowup",
    ArrowDown: "arrowdown",
    ArrowLeft: "arrowleft",
    ArrowRight: "arrowright",
    Backquote: "`",
    Minus: "-",
    Equal: "=",
    BracketLeft: "[",
    BracketRight: "]",
    Semicolon: ";",
    Quote: "'",
    Backslash: "\\",
    Comma: ",",
    Period: ".",
    Slash: "/",
    Home: "home",
    End: "end",
    PageUp: "pageup",
    PageDown: "pagedown",
    Insert: "insert",
    Delete: "delete",
  };
  if (/^F([1-9]|1[0-2])$/.test(code)) return code.toLowerCase();
  return named[code] ?? null;
}

function buildCombo(e: KeyboardEvent): string | null {
  const key = normalizeKey(e);
  if (!key) return null;
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("ctrl");
  if (e.metaKey) mods.push("cmd");
  if (e.altKey) mods.push("alt");
  if (e.shiftKey) mods.push("shift");
  // сама клавиша не может быть модификатором
  if (["controlleft", "controlright", "shiftleft", "shiftright", "altleft", "altright", "metaleft", "metaright"].includes(e.code)) {
    return null;
  }
  const ordered = MOD_ORDER.filter((m) => mods.includes(m));
  return [...ordered, key].join("+");
}

function hasModifier(combo: string): boolean {
  return MOD_ORDER.some((m) => combo.split("+").includes(m));
}

export default function HotkeyRecorder({
  value,
  onChange,
  label,
  taken,
  suspendShortcuts = true,
}: {
  value: string;
  onChange: (combo: string) => void;
  label: string;
  taken?: string[];
  suspendShortcuts?: boolean;
}) {
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const boxRef = useRef<HTMLButtonElement>(null);

  // На время записи отключаем системные хоткеи приложения,
  // чтобы Ctrl+Shift+Space не сработал посреди ввода.
  useEffect(() => {
    if (recording && suspendShortcuts) {
      api.shortcutsSuspend(true).catch(() => {});
      return () => {
        api.shortcutsSuspend(false).catch(() => {});
      };
    }
  }, [recording, suspendShortcuts]);

  useEffect(() => {
    if (!recording) return;
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.code === "Escape") {
        setRecording(false);
        setError(null);
        return;
      }
      if (e.code === "Backspace") {
        onChange("");
        setRecording(false);
        setError(null);
        return;
      }
      const combo = buildCombo(e);
      if (!combo) return; // просто модификатор — ждём основную клавишу
      if (!hasModifier(combo) && !/^f([1-9]|1[0-2])$/.test(combo.split("+").pop() ?? "")) {
        setError("err");
        return;
      }
      if (taken && taken.includes(combo)) {
        setError("conflict");
        return;
      }
      onChange(combo);
      setRecording(false);
      setError(null);
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [recording, onChange, taken]);

  const caps = parseCombo(value);

  return (
    <div>
      <button
        ref={boxRef}
        className={`rec-combo ${recording ? "rec-recording" : ""}`}
        onClick={() => {
          setError(null);
          setRecording(true);
        }}
        title={label}
        aria-label={label}
      >
        {recording ? (
          <kbd className="cap ghost">нажмите сочетание…</kbd>
        ) : caps.length > 0 ? (
          caps.map((c, i) => (
            <kbd className="cap" key={i}>
              {c}
            </kbd>
          ))
        ) : (
          <kbd className="cap ghost">отключено</kbd>
        )}
      </button>
      {error === "err" && <div className="rec-err">Нужен модификатор (или F1–F12)</div>}
      {error === "conflict" && <div className="rec-err">Это сочетание уже занято</div>}
    </div>
  );
}
