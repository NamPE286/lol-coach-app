import { useEffect, useState } from "react";
import type { ItemSnapshot } from "../types";

export const FALLBACK_DDRAGON_VERSION = "16.23.1";

export interface DDragonItem {
  id: number;
  name: string;
  lower: string;
  normalized: string;
}

export function normalizeItemKey(s: string): string {
  return s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/đ/gi, "d")
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "");
}

interface DDragonStore {
  version: string;
  catalog: DDragonItem[];
  championMap: Record<string, string>;
}

let cachedStore: DDragonStore = {
  version: FALLBACK_DDRAGON_VERSION,
  catalog: [],
  championMap: {},
};
let loadPromise: Promise<DDragonStore> | null = null;

export function getItemIconUrl(itemId: number, version = cachedStore.version): string {
  return `https://ddragon.leagueoflegends.com/cdn/${version}/img/item/${itemId}.png`;
}

function normalizeChampKey(raw: string): string {
  return raw.toLowerCase().replace(/[^a-z0-9]/g, "");
}

export function getChampionIconUrl(
  championName: string | null | undefined,
  version = cachedStore.version,
  championMap: Record<string, string> = cachedStore.championMap
): string | null {
  if (!championName) return null;
  const trimmed = championName.trim();
  if (!trimmed) return null;
  const norm = normalizeChampKey(trimmed);
  const resolved =
    championMap[trimmed.toLowerCase()] ||
    championMap[norm] ||
    trimmed.replace(/[^a-zA-Z0-9]/g, "");
  if (!resolved) return null;
  return `https://ddragon.leagueoflegends.com/cdn/${version}/img/champion/${resolved}.png`;
}

type ItemJsonPayload = {
  data?: Record<
    string,
    {
      name?: string;
      gold?: { purchasable?: boolean };
      maps?: Record<string, boolean>;
      inStore?: boolean;
    }
  >;
};

function indexItemsIntoMap(
  json: ItemJsonPayload,
  catalogMap: Map<string, { item: DDragonItem; score: number }>
) {
  for (const [idStr, meta] of Object.entries(json.data ?? {})) {
    const id = Number(idStr);
    const name = meta.name?.trim();
    if (!id || !name || name.length < 3) continue;
    const srMap = meta.maps?.["11"] !== false ? 4 : 0;
    const purchasable = meta.gold?.purchasable ? 2 : 0;
    const inStore = meta.inStore !== false ? 1 : 0;
    const score = srMap + purchasable + inStore;
    const lower = name.toLowerCase();
    const existing = catalogMap.get(lower);
    if (!existing || score > existing.score) {
      catalogMap.set(lower, {
        item: { id, name, lower, normalized: normalizeItemKey(name) },
        score,
      });
    }
  }
}

async function fetchDDragon(): Promise<DDragonStore> {
  try {
    const vResp = await fetch("https://ddragon.leagueoflegends.com/api/versions.json");
    let version = FALLBACK_DDRAGON_VERSION;
    if (vResp.ok) {
      const versions = (await vResp.json()) as string[];
      if (Array.isArray(versions) && versions.length > 0 && versions[0]) {
        version = versions[0];
      }
    }

    const [iEnResp, iViResp, cResp] = await Promise.all([
      fetch(`https://ddragon.leagueoflegends.com/cdn/${version}/data/en_US/item.json`),
      fetch(`https://ddragon.leagueoflegends.com/cdn/${version}/data/vi_VN/item.json`),
      fetch(`https://ddragon.leagueoflegends.com/cdn/${version}/data/en_US/champion.json`),
    ]);

    const catalogMap = new Map<string, { item: DDragonItem; score: number }>();
    if (iEnResp.ok) {
      indexItemsIntoMap((await iEnResp.json()) as ItemJsonPayload, catalogMap);
    }
    if (iViResp.ok) {
      indexItemsIntoMap((await iViResp.json()) as ItemJsonPayload, catalogMap);
    }

    const championMap: Record<string, string> = {};
    if (cResp.ok) {
      const cJson = (await cResp.json()) as {
        data?: Record<string, { id?: string; name?: string }>;
      };
      for (const [key, meta] of Object.entries(cJson.data ?? {})) {
        const champId = meta.id || key;
        championMap[champId.toLowerCase()] = champId;
        championMap[normalizeChampKey(champId)] = champId;
        if (meta.name) {
          championMap[meta.name.toLowerCase()] = champId;
          championMap[normalizeChampKey(meta.name)] = champId;
        }
      }
    }

    const catalog = Array.from(catalogMap.values())
      .map((v) => v.item)
      .sort((a, b) => b.lower.length - a.lower.length);

    cachedStore = { version, catalog, championMap };
  } catch {
    // Keep fallback version cleanly
  }
  return cachedStore;
}

export function loadDDragon(): Promise<DDragonStore> {
  if (!loadPromise) {
    loadPromise = fetchDDragon();
  }
  return loadPromise;
}

function isWordBoundaryChar(ch: string | undefined): boolean {
  if (!ch) return true;
  return !/[\p{L}\p{N}]/u.test(ch);
}

export function matchItemsInText(
  text: string | null | undefined,
  catalog: DDragonItem[],
  maxItems = 4
): ItemSnapshot[] {
  if (!text || catalog.length === 0) return [];
  const lowerText = text.toLowerCase();
  const found: ItemSnapshot[] = [];
  const seenIds = new Set<number>();
  const occupied: Array<[number, number]> = [];

  for (const item of catalog) {
    if (found.length >= maxItems) break;
    if (seenIds.has(item.id)) continue;
    const idx = lowerText.indexOf(item.lower);
    if (idx === -1) continue;
    const end = idx + item.lower.length;
    if (
      !isWordBoundaryChar(lowerText[idx - 1]) ||
      !isWordBoundaryChar(lowerText[end])
    ) {
      continue;
    }
    const overlaps = occupied.some(([s, e]) => !(end <= s || idx >= e));
    if (overlaps) continue;
    occupied.push([idx, end]);
    seenIds.add(item.id);
    found.push({ id: item.id, name: item.name });
  }
  return found;
}

export function findItemByName(
  name: string | null | undefined,
  catalog: DDragonItem[]
): ItemSnapshot | null {
  if (!name || catalog.length === 0) return null;
  const trimmed = name.trim();
  if (!trimmed) return null;

  const candidates: string[] = [trimmed];
  const parenMatch = trimmed.match(/^(.*?)\(([^)]+)\)/);
  if (parenMatch) {
    if (parenMatch[1]?.trim()) candidates.push(parenMatch[1].trim());
    if (parenMatch[2]?.trim()) candidates.push(parenMatch[2].trim());
  }
  for (const part of trimmed.split(/[\/+,]/)) {
    const clean = part.trim();
    if (clean && !candidates.includes(clean)) {
      candidates.push(clean);
    }
  }

  for (const cand of candidates) {
    const lower = cand.toLowerCase();
    const exactLower = catalog.find((it) => it.lower === lower);
    if (exactLower) return { id: exactLower.id, name: exactLower.name };

    const norm = normalizeItemKey(cand);
    if (norm) {
      const exactNorm = catalog.find((it) => it.normalized === norm);
      if (exactNorm) return { id: exactNorm.id, name: exactNorm.name };
    }

    const fuzzy = matchItemsInText(cand, catalog, 1);
    if (fuzzy[0]) return fuzzy[0];

    if (norm.length >= 4) {
      const contained = catalog.find(
        (it) => it.normalized.length >= 4 && norm.includes(it.normalized)
      );
      if (contained) return { id: contained.id, name: contained.name };
    }
  }

  return null;
}

export function useDDragon() {
  const [store, setStore] = useState<DDragonStore>(cachedStore);

  useEffect(() => {
    let active = true;
    loadDDragon().then((res) => {
      if (active) setStore(res);
    });
    return () => {
      active = false;
    };
  }, []);

  return {
    version: store.version,
    catalog: store.catalog,
    championMap: store.championMap,
    findItems: (text: string | null | undefined, maxItems = 4) =>
      matchItemsInText(text, store.catalog, maxItems),
    findItemByName: (name: string | null | undefined) =>
      findItemByName(name, store.catalog),
    getChampionIcon: (name: string | null | undefined) =>
      getChampionIconUrl(name, store.version, store.championMap),
  };
}
