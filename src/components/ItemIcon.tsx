import React, { useEffect, useState } from "react";
import { Check, Compass, ShieldCheck } from "lucide-react";
import type { BuildPathItem, ItemSnapshot } from "../types";
import { getItemIconUrl, normalizeItemKey, useDDragon } from "../utils/ddragon";
import { getUiStrings } from "../i18n";

interface ItemIconProps {
  item: ItemSnapshot;
  size?: "xs" | "sm" | "md" | "lg" | "xl";
  version?: string;
}

const SIZE_CLASSES: Record<"xs" | "sm" | "md" | "lg" | "xl", string> = {
  xs: "w-5 h-5 rounded-[2px]",
  sm: "w-7 h-7 rounded-[2px]",
  md: "w-8 h-8 rounded-[2px]",
  lg: "w-10 h-10 rounded-[2px]",
  xl: "w-11 h-11 rounded-[2px]",
};

export const ItemIcon: React.FC<ItemIconProps> = ({
  item,
  size = "sm",
  version,
}) => {
  const dd = useDDragon();
  const [failed, setFailed] = useState(false);
  const ver = version ?? dd.version;

  useEffect(() => {
    setFailed(false);
  }, [item.id, ver]);

  if (!item.id || failed) {
    const abbr =
      item.name
        .split(/\s+/)
        .filter(Boolean)
        .slice(0, 2)
        .map((w) => w[0]?.toUpperCase() ?? "")
        .join("") || "?";
    return (
      <span
        title={item.name}
        className={`${SIZE_CLASSES[size]} inline-flex items-center justify-center bg-[#010A13] border border-[#785A28] text-[10px] font-bold text-[#C8AA6E] shrink-0 select-none`}
      >
        {abbr}
      </span>
    );
  }

  return (
    <img
      src={getItemIconUrl(item.id, ver)}
      alt={item.name}
      title={item.name}
      onError={() => setFailed(true)}
      className={`${SIZE_CLASSES[size]} border border-[#785A28] hover:border-[#C8AA6E] bg-[#010A13] object-cover shrink-0 shadow-[inset_0_0_4px_rgba(0,0,0,0.8)] transition-colors`}
    />
  );
};

interface ItemIconRowProps {
  items: ItemSnapshot[];
  size?: "xs" | "sm" | "md";
  showNames?: boolean;
  slots?: number;
  emptyText?: string;
}

export const ItemIconRow: React.FC<ItemIconRowProps> = ({
  items,
  size = "sm",
  showNames = false,
  slots,
  emptyText,
}) => {
  const { version } = useDDragon();
  const emptyCount =
    typeof slots === "number" && slots > (items?.length ?? 0)
      ? slots - (items?.length ?? 0)
      : 0;

  if ((!items || items.length === 0) && !slots) {
    return emptyText ? (
      <span className="text-xs text-[#A09B8C] italic">{emptyText}</span>
    ) : null;
  }

  return (
    <div className="space-y-1">
      <div className="flex flex-wrap items-center gap-1">
        {items.map((item, idx) => (
          <ItemIcon
            key={`${item.id}-${idx}`}
            item={item}
            size={size}
            version={version}
          />
        ))}
        {Array.from({ length: emptyCount }).map((_, idx) => (
          <span
            key={`empty-${idx}`}
            className={`${SIZE_CLASSES[size]} border border-[#463714]/70 bg-[#010A13]/85 shrink-0`}
          />
        ))}
      </div>
      {showNames && items.length > 0 && (
        <p className="text-[10px] text-[#A09B8C] leading-tight truncate">
          {items.map((i) => i.name).join(" · ")}
        </p>
      )}
    </div>
  );
};

interface BuildHintBadgeProps {
  hint: string;
  compact?: boolean;
}

export const BuildHintBadge: React.FC<BuildHintBadgeProps> = ({
  hint,
  compact = false,
}) => {
  const { version, findItems } = useDDragon();
  const matched = findItems(hint, compact ? 2 : 3);

  return (
    <div
      className={`flex items-center gap-2 rounded-[2px] bg-[#0B172B] border border-[#785A28] border-l-2 border-l-[#C89B3C] text-[#F0E6D2] ${
        compact ? "px-2 py-1 text-[11px]" : "px-2.5 py-1.5 text-xs"
      }`}
    >
      <Compass className="w-3.5 h-3.5 text-[#C89B3C] shrink-0" />
      <span title={hint} className="line-clamp-2 font-medium flex-1 leading-snug">
        {hint}
      </span>
      {matched.length > 0 && (
        <div className="flex items-center gap-1 shrink-0">
          {matched.map((item) => (
            <ItemIcon
              key={item.id}
              item={item}
              size={compact ? "xs" : "sm"}
              version={version}
            />
          ))}
        </div>
      )}
    </div>
  );
};

interface BuildPathGridProps {
  items: BuildPathItem[];
  ownedItems?: ItemSnapshot[];
  buildHint?: string | null;
  uiLanguage: string;
  compact?: boolean;
}

export const BuildPathGrid: React.FC<BuildPathGridProps> = ({
  items,
  ownedItems = [],
  buildHint,
  uiLanguage,
  compact = false,
}) => {
  const { version, findItemByName } = useDDragon();
  const t = getUiStrings(uiLanguage);

  if (!items || items.length === 0) return null;

  const ownedIds = new Set(ownedItems.map((it) => it.id).filter(Boolean));
  const ownedNorms = new Set(
    ownedItems.map((it) => normalizeItemKey(it.name)).filter(Boolean)
  );

  let foundNext = false;
  const resolved = items.slice(0, 6).map((step, idx) => {
    const matched = findItemByName(step.name);
    const stepNorm = normalizeItemKey(step.name);
    const owned =
      (matched && matched.id ? ownedIds.has(matched.id) : false) ||
      (stepNorm ? ownedNorms.has(stepNorm) : false);
    const isNext = !owned && !foundNext;
    if (isNext) foundNext = true;
    return {
      step,
      idx,
      matched,
      owned,
      isNext,
    };
  });

  return (
    <div
      className={`rounded-[2px] border border-[#785A28]/85 bg-[#050E1C]/95 ${
        compact ? "p-1.5" : "p-2.5"
      }`}
    >
      <div className="flex items-center justify-between gap-2 mb-1.5">
        <span className="font-lol-display text-[10px] font-bold uppercase tracking-[0.11em] text-[#C89B3C] flex items-center gap-1">
          <ShieldCheck className="w-3.5 h-3.5 text-[#0AC8B9]" />
          {t.buildPathTitle}
        </span>
      </div>

      {buildHint && (
        <div className="mb-1.5">
          <BuildHintBadge hint={buildHint} compact={compact} />
        </div>
      )}

      <div
        className={
          compact
            ? "grid grid-cols-3 gap-1.5"
            : "grid grid-cols-3 sm:grid-cols-6 gap-2"
        }
      >
        {resolved.map(({ step, idx, matched, owned, isNext }) => {
          const itemPayload: ItemSnapshot = matched ?? {
            id: 0,
            name: step.name,
          };
          return (
            <div
              key={`${step.name}-${idx}`}
              title={`${idx + 1}. ${step.name}${step.tag ? ` (${step.tag})` : ""}`}
              className={`flex flex-col items-center rounded-[2px] border text-center transition ${
                compact ? "p-1.5" : "p-2"
              } ${
                owned
                  ? "border-[#2ED88B]/80 bg-[#082219]/85"
                  : isNext
                  ? "border-[#C89B3C] bg-[#1E1708]/95 shadow-[0_0_10px_rgba(200,155,60,0.35)]"
                  : "border-[#463714]/90 bg-[#091428]/85"
              }`}
            >
              {/* Top meta row so badges never obscure the item icon */}
              <div className="w-full flex items-center justify-between gap-1 mb-1 min-h-[15px]">
                <span
                  className={`min-w-[15px] h-[15px] px-1 rounded-[2px] text-[9px] font-bold flex items-center justify-center border ${
                    owned
                      ? "bg-[#0E3629] text-[#6EE7B7] border-[#2ED88B]"
                      : isNext
                      ? "bg-[#C89B3C] text-[#010A13] border-[#F0E6D2]"
                      : "bg-[#010A13] text-[#C8AA6E] border-[#785A28]"
                  }`}
                >
                  {owned ? <Check className="w-2.5 h-2.5" /> : idx + 1}
                </span>

                {isNext && (
                  <span className="px-1 rounded-[2px] bg-[#C89B3C] text-[#010A13] font-bold text-[8px] tracking-wider uppercase leading-[14px]">
                    {t.nextItemBadge}
                  </span>
                )}
              </div>

              {/* Unobstructed item icon */}
              <div className="flex items-center justify-center my-0.5">
                <ItemIcon
                  item={itemPayload}
                  size={compact ? "lg" : "xl"}
                  version={version}
                />
              </div>

              <span className="mt-1 w-full truncate text-[10px] font-semibold text-[#F0E6D2] leading-tight">
                {step.name}
              </span>
              {step.tag && (
                <span className="w-full truncate text-[9px] text-[#0AC8B9] leading-tight">
                  {step.tag}
                </span>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
};
