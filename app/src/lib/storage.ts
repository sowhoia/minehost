/**
 * Настройки, которые обидно вводить заново при каждом запуске.
 *
 * Всё здесь обязано переживать мусор в хранилище: localStorage правят руками,
 * его обрывает на середине записи выключение питания, а приватный режим умеет
 * бросать прямо из getItem. Упавший разбор на старте — это чёрное окно вместо
 * приложения, поэтому любая ошибка тут молча откатывается к значению по
 * умолчанию.
 */
import type { Recent } from "./types";

export const KEYS = {
  name: "mh-name",
  source: "mh-src",
  port: "mh-port",
  jar: "mh-jar",
  ram: "mh-ram",
  recents: "mh-recents",
  worldName: "mh-world-name",
  voicePort: "mh-voice-port",
  maxPlayers: "mh-max-players",
  notifyMuted: "mh-notify-muted",
} as const;

/** Сколько миров помним во вкладке «Недавние». */
export const RECENTS_LIMIT = 8;

/** null — хранилище недоступно (прогрев статического фоллбэка, приватный режим). */
function store(): Storage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

export function readString(key: string, fallback: string): string {
  try {
    return store()?.getItem(key) ?? fallback;
  } catch {
    return fallback;
  }
}

export function writeString(key: string, value: string): void {
  try {
    store()?.setItem(key, value);
  } catch {
    /* хранилище переполнено или запрещено — настройки просто не переживут перезапуск */
  }
}

export function readBool(key: string, fallback: boolean): boolean {
  try {
    const raw = store()?.getItem(key);
    if (raw === "true" || raw === "1") return true;
    if (raw === "false" || raw === "0") return false;
    return fallback;
  } catch {
    return fallback;
  }
}

export function writeBool(key: string, value: boolean): void {
  writeString(key, value ? "true" : "false");
}

/** Читает строку, но только если она одна из разрешённых (иначе fallback). */
export function readEnum<T extends string>(key: string, allowed: readonly T[], fallback: T): T {
  const raw = readString(key, fallback);
  return (allowed as readonly string[]).includes(raw) ? (raw as T) : fallback;
}

function isRecent(v: unknown): v is Recent {
  if (typeof v !== "object" || v === null) return false;
  const r = v as Record<string, unknown>;
  return (
    typeof r.code === "string" &&
    typeof r.world === "string" &&
    typeof r.at === "number" &&
    (r.pinned === undefined || typeof r.pinned === "boolean")
  );
}

/** Битую или чужую запись отбрасываем целиком, а не роняем приложение. */
export function loadRecents(): Recent[] {
  let raw: string | null | undefined;
  try {
    raw = store()?.getItem(KEYS.recents);
  } catch {
    return [];
  }
  if (!raw) return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter(isRecent) : [];
  } catch {
    return [];
  }
}

export function saveRecents(list: Recent[]): void {
  writeString(KEYS.recents, JSON.stringify(list));
}

/**
 * Чистое обновление списка: свежий мир наверх, дубль по коду убираем,
 * флаг `pinned: true` сохраняем, длину режем до RECENTS_LIMIT.
 */
export function pushRecent(
  list: Recent[],
  code: string,
  world: string,
  at: number = Date.now(),
): Recent[] {
  const existing = list.find((r) => r.code === code);
  const entry: Recent = existing?.pinned ? { code, world, at, pinned: true } : { code, world, at };
  return [entry, ...list.filter((r) => r.code !== code)].slice(0, RECENTS_LIMIT);
}

/** Чистое удаление мира из списка недавних по коду. */
export function removeRecent(list: Recent[], code: string): Recent[] {
  return list.filter((r) => r.code !== code);
}

/** Чистое переключение закрепления мира по коду. */
export function togglePinRecent(list: Recent[], code: string): Recent[] {
  return list.map((r) => (r.code === code ? { ...r, pinned: !r.pinned } : r));
}

/** Сортировка недавних: сначала закреплённые (по убыванию `at`), затем остальные (по убыванию `at`). */
export function sortRecents(list: Recent[]): Recent[] {
  return [...list].sort((a, b) => {
    const ap = a.pinned ? 1 : 0;
    const bp = b.pinned ? 1 : 0;
    if (ap !== bp) return bp - ap;
    return b.at - a.at;
  });
}
