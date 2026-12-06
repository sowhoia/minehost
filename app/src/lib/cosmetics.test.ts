import { describe, expect, it } from "vitest";

import { BIOMES, SKINS, biomeFor, hashStr, skinFor } from "./cosmetics";

describe("hashStr", () => {
  it("детерминирован — один и тот же друг выглядит одинаково между запусками", () => {
    expect(hashStr("Стив")).toBe(hashStr("Стив"));
  });

  it("никогда не отрицательный: иначе индекс в массиве уехал бы за границу", () => {
    // строка, на которой сумма переполняет 32-битный int в минус
    for (const s of ["", "z".repeat(64), "Гриферъ", "🙂🙂🙂", " "]) {
      expect(hashStr(s)).toBeGreaterThanOrEqual(0);
    }
  });
});

describe("skinFor / biomeFor", () => {
  it("имеют расширенные палитры из 8 скинов и 6 биомов с валидными полями", () => {
    expect(SKINS).toHaveLength(8);
    expect(BIOMES).toHaveLength(6);
    for (const skin of SKINS) {
      expect(skin.skin).toMatch(/^#[0-9a-f]{6}$/i);
      expect(skin.hair).toMatch(/^#[0-9a-f]{6}$/i);
      expect(skin.eye).toMatch(/^#[0-9a-f]{6}$/i);
    }
    for (const biome of BIOMES) {
      expect(biome.sky).toMatch(/^#[0-9a-f]{6}$/i);
      expect(biome.skyTop).toMatch(/^#[0-9a-f]{6}$/i);
      expect(biome.grass).toMatch(/^#[0-9a-f]{6}$/i);
      expect(biome.grassHi).toMatch(/^#[0-9a-f]{6}$/i);
      expect(biome.dirt).toMatch(/^#[0-9a-f]{6}$/i);
      expect(biome.sun).toMatch(/^#[0-9a-f]{6}$/i);
    }
  });

  it("всегда попадают в существующий элемент", () => {
    for (const name of ["", "Alex", "Стив", "🙂", "x".repeat(200)]) {
      expect(SKINS).toContain(skinFor(name));
      expect(BIOMES).toContain(biomeFor(name));
    }
  });

  it("стабильны для одного и того же имени", () => {
    expect(skinFor("Alex")).toBe(skinFor("Alex"));
    expect(biomeFor("mh:abc")).toBe(biomeFor("mh:abc"));
  });
});
