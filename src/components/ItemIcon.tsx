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
  xs: "w-5 h-5 rounded",
  sm: "w-7 h-7 rounded-md",
  md: "w-8 h-8 rounded-md",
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
        className="inline-flex items-center px-1.5 py-0.5 rounded bg-[#161f33] border border-[#25314d] text-[10px] text-slate-200 max-w-[110px] truncate"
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
      className={`${SIZE_CLASSES[size]} border border-[#c8aa6e]/40 bg-[#0a0e17] object-cover shrink-0 shadow-sm`}
    />
  );
};

interface ItemIconRowProps {
  items: ItemSnapshot[];
  size?: "xs" | "sm" | "md";
  showNames?: boolean;
  emptyText?: string;
}

export const ItemIconRow: React.FC<ItemIconRowProps> = ({
  items,
  size = "sm",
  showNames = false,
  emptyText,
}) => {
  const { version } = useDDragon();

  if (!items || items.length === 0) {
    return emptyText ? (
      <span className="text-xs text-slate-500 italic">{emptyText}</span>
    ) : null;
  }

  return (
    <div className="space-y-1">
      <div className="flex flex-wrap items-center gap-1.5">
        {items.map((item, idx) => (
          <ItemIcon
            key={`${item.id}-${idx}`}
            item={item}
            size={size}
            version={version}
          />
        ))}
      </div>
      {showNames && (
        <p className="text-[10px] text-slate-400 leading-tight truncate">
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
      className={`flex items-center gap-2 rounded-lg bg-[#c8aa6e]/15 border border-[#c8aa6e]/40 text-[#f0e6d2] ${
        compact ? "px-2 py-1 text-[11px]" : "px-2.5 py-1.5 text-xs"
      }`}
    >
      <Compass className="w-3.5 h-3.5 text-[#c8aa6e] shrink-0" />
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
