/**
 * Косметика: пиксельная «голова» игрока и превью мира в «Недавних».
 * Всё выводится из имени/кода детерминированно — один и тот же друг всегда
 * выглядит одинаково, при этом ничего не нужно хранить и синхронизировать.
 */

export type Skin = {
  skin: string;
  hair: string;
  eye: string;
  accent?: string;
};

export type Biome = {
  sky: string;
  skyTop: string;
  grass: string;
  grassHi: string;
  dirt: string;
  sun: string;
  tree?: string;
  accent?: string;
};

export const SKINS: readonly Skin[] = [
  // Steve
  { skin: "#a06a44", hair: "#3a2a1a", eye: "#4c4699", accent: "#00a8a8" },
  // Alex
  { skin: "#f0c8a0", hair: "#d2792f", eye: "#4a8f6b", accent: "#6eb854" },
  // Creeper
  { skin: "#54a04a", hair: "#3a6e33", eye: "#143010", accent: "#7ce06b" },
  // Enderman
  { skin: "#2c2436", hair: "#161020", eye: "#c060ff", accent: "#8c46d4" },
  // Diamond Knight
  { skin: "#c98e5e", hair: "#1e2430", eye: "#3fd0d0", accent: "#67d4ff" },
  // Savanna / Explorer
  { skin: "#d99a7a", hair: "#9a4f2a", eye: "#5a3a20", accent: "#f3c63a" },
  // Frost / Skeleton
  { skin: "#d0d8e2", hair: "#8490a3", eye: "#1e2430", accent: "#8fd8ff" },
  // Sculk / Warden
  { skin: "#243440", hair: "#121b22", eye: "#44e5d8", accent: "#b478ff" },
];

export const BIOMES: readonly Biome[] = [
  // Plains
  {
    sky: "#3b6ea5",
    skyTop: "#6fa8d8",
    grass: "#5fa84e",
    grassHi: "#7ec85f",
    dirt: "#7a5230",
    sun: "#fff2b0",
    tree: "#387a32",
    accent: "#f3c63a",
  },
  // End
  {
    sky: "#241636",
    skyTop: "#442a63",
    grass: "#7d3fb0",
    grassHi: "#a866e0",
    dirt: "#351e4a",
    sun: "#d6a0ff",
    tree: "#191026",
    accent: "#b478ff",
  },
  // Nether
  {
    sky: "#5a1e14",
    skyTop: "#8a2e1c",
    grass: "#c0431f",
    grassHi: "#e0612f",
    dirt: "#42150e",
    sun: "#ffb070",
    tree: "#7d1c2e",
    accent: "#ff8c42",
  },
  // Snowy Tundra
  {
    sky: "#73a4cf",
    skyTop: "#b2d6ed",
    grass: "#e6f0f7",
    grassHi: "#ffffff",
    dirt: "#828a96",
    sun: "#fffae0",
    tree: "#2f574e",
    accent: "#67d4ff",
  },
  // Lush Cave
  {
    sky: "#19362e",
    skyTop: "#285447",
    grass: "#57a649",
    grassHi: "#84d962",
    dirt: "#574437",
    sun: "#ffd166",
    tree: "#3a7d44",
    accent: "#f279b8",
  },
  // Cherry Grove
  {
    sky: "#6e96d1",
    skyTop: "#a6c5ed",
    grass: "#68b054",
    grassHi: "#8fd46a",
    dirt: "#7a5236",
    sun: "#fff4c2",
    tree: "#f2a6c2",
    accent: "#ffc2da",
  },
];

/** Дешёвый детерминированный хеш строки (вариант djb2/31). */
export function hashStr(s: string): number {
  let h = 0;
  for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0;
  return Math.abs(h);
}

export function skinFor(name: string): Skin {
  return SKINS[hashStr(name) % SKINS.length];
}

export function biomeFor(code: string): Biome {
  return BIOMES[hashStr(code) % BIOMES.length];
}
