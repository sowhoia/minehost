import { afterEach, beforeEach, describe, expect, it } from "vitest";

import {
  KEYS,
  RECENTS_LIMIT,
  loadRecents,
  pushRecent,
  readBool,
  readEnum,
  readString,
  removeRecent,
  sortRecents,
  togglePinRecent,
  writeBool,
} from "./storage";
import type { Recent } from "./types";

/** Минимальный localStorage в памяти — тесты идут в node-окружении. */
function fakeStorage(initial: Record<string, string> = {}) {
  const map = new Map(Object.entries(initial));
  return {
    getItem: (k: string) => map.get(k) ?? null,
    setItem: (k: string, v: string) => void map.set(k, v),
    removeItem: (k: string) => void map.delete(k),
    clear: () => map.clear(),
    key: (i: number) => [...map.keys()][i] ?? null,
    get length() {
      return map.size;
    },
  } as Storage;
}

function useStorage(s: Storage | undefined) {
  (globalThis as { localStorage?: Storage }).localStorage = s as Storage;
}

afterEach(() => {
  delete (globalThis as { localStorage?: Storage }).localStorage;
});

describe("KEYS / RECENTS_LIMIT", () => {
  it("содержит новые ключи и лимит 8", () => {
    expect(RECENTS_LIMIT).toBe(8);
    expect(KEYS.worldName).toBe("mh-world-name");
    expect(KEYS.voicePort).toBe("mh-voice-port");
    expect(KEYS.maxPlayers).toBe("mh-max-players");
    expect(KEYS.notifyMuted).toBe("mh-notify-muted");
  });
});

describe("loadRecents", () => {
  it("читает корректный список и сохраняет pinned", () => {
    useStorage(
      fakeStorage({
        [KEYS.recents]: JSON.stringify([
          { code: "mh:a", world: "Мир", at: 5 },
          { code: "mh:b", world: "Закреп", at: 10, pinned: true },
        ]),
      }),
    );
    expect(loadRecents()).toEqual([
      { code: "mh:a", world: "Мир", at: 5 },
      { code: "mh:b", world: "Закреп", at: 10, pinned: true },
    ]);
  });

  it("не падает на битом JSON — именно из-за этого приложение раньше не стартовало", () => {
    useStorage(fakeStorage({ [KEYS.recents]: "{оборванная запись" }));
    expect(loadRecents()).toEqual([]);
  });

  it("отбрасывает записи не той формы, но сохраняет валидные", () => {
    useStorage(
      fakeStorage({
        [KEYS.recents]: JSON.stringify([
          { code: "mh:ok", world: "Хороший", at: 1 },
          { code: 42, world: "Кривой", at: 2 },
          { code: "mh:bad-pin", world: "Битый пин", at: 3, pinned: "yes" },
          null,
          "строка",
          { code: "mh:no-at", world: "Без времени" },
        ]),
      }),
    );
    expect(loadRecents()).toEqual([{ code: "mh:ok", world: "Хороший", at: 1 }]);
  });

  it("возвращает пустой список, если JSON — не массив", () => {
    useStorage(fakeStorage({ [KEYS.recents]: '{"code":"mh:a"}' }));
    expect(loadRecents()).toEqual([]);
  });

  it("работает без localStorage вообще", () => {
    useStorage(undefined);
    expect(loadRecents()).toEqual([]);
  });
});

describe("pushRecent", () => {
  const mk = (code: string, at = 0, pinned?: boolean): Recent =>
    pinned !== undefined ? { code, world: code.toUpperCase(), at, pinned } : { code, world: code.toUpperCase(), at };

  it("кладёт свежий мир наверх", () => {
    const out = pushRecent([mk("mh:a")], "mh:b", "Б", 10);
    expect(out.map((r) => r.code)).toEqual(["mh:b", "mh:a"]);
  });

  it("схлопывает повторный вход в тот же мир, а не плодит дубли", () => {
    const list = [mk("mh:a", 1), mk("mh:b", 2)];
    const out = pushRecent(list, "mh:b", "Б заново", 99);
    expect(out.map((r) => r.code)).toEqual(["mh:b", "mh:a"]);
    expect(out[0]).toEqual({ code: "mh:b", world: "Б заново", at: 99 });
  });

  it("сохраняет pinned: true при повторном входе в закреплённый мир", () => {
    const list = [mk("mh:a", 1), mk("mh:b", 2, true)];
    const out = pushRecent(list, "mh:b", "Б обновлённый", 100);
    expect(out[0]).toEqual({ code: "mh:b", world: "Б обновлённый", at: 100, pinned: true });
  });

  it("держит длину в пределах лимита", () => {
    let list: Recent[] = [];
    for (let i = 0; i < RECENTS_LIMIT + 3; i++) list = pushRecent(list, `mh:${i}`, `М${i}`, i);
    expect(list).toHaveLength(RECENTS_LIMIT);
    // самый свежий остался, самый старый вытеснен
    expect(list[0].code).toBe(`mh:${RECENTS_LIMIT + 2}`);
    expect(list.map((r) => r.code)).not.toContain("mh:0");
  });

  it("не мутирует переданный список", () => {
    const list = [mk("mh:a")];
    pushRecent(list, "mh:b", "Б", 1);
    expect(list).toHaveLength(1);
  });
});

describe("removeRecent / togglePinRecent / sortRecents", () => {
  const sample: Recent[] = [
    { code: "mh:1", world: "Один", at: 10 },
    { code: "mh:2", world: "Два", at: 30, pinned: true },
    { code: "mh:3", world: "Три", at: 50 },
    { code: "mh:4", world: "Четыре", at: 20, pinned: true },
  ];

  it("удаляет мир по коду без мутации исходного массива", () => {
    const out = removeRecent(sample, "mh:2");
    expect(out.map((r) => r.code)).toEqual(["mh:1", "mh:3", "mh:4"]);
    expect(sample).toHaveLength(4);
  });

  it("переключает закрепление без мутации исходного массива", () => {
    const pinned = togglePinRecent(sample, "mh:1");
    expect(pinned.find((r) => r.code === "mh:1")?.pinned).toBe(true);
    expect(sample[0].pinned).toBeUndefined();

    const unpinned = togglePinRecent(pinned, "mh:2");
    expect(unpinned.find((r) => r.code === "mh:2")?.pinned).toBe(false);
  });

  it("сортирует: сначала закреплённые по убыванию at, потом остальные по убыванию at", () => {
    const sorted = sortRecents(sample);
    expect(sorted.map((r) => r.code)).toEqual(["mh:2", "mh:4", "mh:3", "mh:1"]);
    // исходный массив не изменён
    expect(sample.map((r) => r.code)).toEqual(["mh:1", "mh:2", "mh:3", "mh:4"]);
  });
});

describe("readString / readEnum / readBool / writeBool", () => {
  beforeEach(() => useStorage(fakeStorage({ [KEYS.source]: "jar", [KEYS.name]: "Стив" })));

  it("отдаёт сохранённое значение", () => {
    expect(readString(KEYS.name, "Player")).toBe("Стив");
    expect(readEnum(KEYS.source, ["lan", "port", "jar"] as const, "lan")).toBe("jar");
  });

  it("подставляет умолчание, когда ключа нет", () => {
    expect(readString("нет-такого", "Player")).toBe("Player");
  });

  it("не пропускает значение вне списка (испорченная или устаревшая настройка)", () => {
    useStorage(fakeStorage({ [KEYS.source]: "ftp" }));
    expect(readEnum(KEYS.source, ["lan", "port", "jar"] as const, "lan")).toBe("lan");
  });

  it("читает и пишет булевы флаги с безопасным откатом к fallback", () => {
    expect(readBool(KEYS.notifyMuted, false)).toBe(false);
    expect(readBool(KEYS.notifyMuted, true)).toBe(true);

    writeBool(KEYS.notifyMuted, true);
    expect(readBool(KEYS.notifyMuted, false)).toBe(true);

    writeBool(KEYS.notifyMuted, false);
    expect(readBool(KEYS.notifyMuted, true)).toBe(false);

    useStorage(fakeStorage({ [KEYS.notifyMuted]: "garbage" }));
    expect(readBool(KEYS.notifyMuted, true)).toBe(true);
    expect(readBool(KEYS.notifyMuted, false)).toBe(false);

    useStorage(fakeStorage({ [KEYS.notifyMuted]: "1" }));
    expect(readBool(KEYS.notifyMuted, false)).toBe(true);

    useStorage(fakeStorage({ [KEYS.notifyMuted]: "0" }));
    expect(readBool(KEYS.notifyMuted, true)).toBe(false);
  });
});
