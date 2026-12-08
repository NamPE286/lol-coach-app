import React, { useState } from "react";
import { Compass } from "lucide-react";
import type { ItemSnapshot } from "../types";
import { getItemIconUrl, useDDragon } from "../utils/ddragon";

interface ItemIconProps {
  item: ItemSnapshot;
  size?: "xs" | "sm" | "md";
  version?: string;
}

const SIZE_CLASSES: Record<"xs" | "sm" | "md", string> = {
  xs: "w-5 h-5 rounded-[2px]",
  sm: "w-7 h-7 rounded-[2px]",
  md: "w-8 h-8 rounded-[2px]",
};

export const ItemIcon: React.FC<ItemIconProps> = ({
  item,
  size = "sm",
  version,
}) => {
  const dd = useDDragon();
  const [failed, setFailed] = useState(false);
  const ver = version ?? dd.version;

  if (!item.id || failed) {
    return (
      <span
        title={item.name}
        className="inline-flex items-center px-1.5 py-0.5 rounded-[2px] bg-[#010A13] border border-[#785A28] text-[10px] text-[#F0E6D2] max-w-[110px] truncate"
      >
        {item.name}
      </span>
    );
  }

  return (
    <img
      src={getItemIconUrl(item.id, ver)}
      alt={item.name}
      title={item.name}
      loading="lazy"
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
      <span className="truncate font-medium flex-1">{hint}</span>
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
