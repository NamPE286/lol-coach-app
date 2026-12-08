import React, { useState } from "react";
import { useDDragon } from "../utils/ddragon";

interface ChampionAvatarProps {
  champion: string;
  level?: number;
  isMe?: boolean;
  isAlly?: boolean;
  isDead?: boolean;
  respawnSecs?: number;
  size?: "sm" | "md" | "lg";
}

const SIZE_MAP = {
  sm: { box: "w-9 h-9", badge: "text-[9px] px-1 min-w-[16px] h-4" },
  md: { box: "w-12 h-12", badge: "text-[10px] px-1 min-w-[18px] h-4" },
  lg: { box: "w-14 h-14", badge: "text-[11px] px-1.5 min-w-[20px] h-5" },
};

export const ChampionAvatar: React.FC<ChampionAvatarProps> = ({
  champion,
  level,
  isMe = false,
  isAlly = true,
  isDead = false,
  respawnSecs = 0,
  size = "md",
}) => {
  const { getChampionIcon } = useDDragon();
  const [failed, setFailed] = useState(false);
  const src = getChampionIcon(champion);
  const sz = SIZE_MAP[size];

  const ringClass = isMe
    ? "border-2 border-[#C89B3C] shadow-[0_0_12px_rgba(200,155,60,0.45)]"
    : isAlly
    ? "border-2 border-[#0AC8B9]/75 shadow-[0_0_8px_rgba(10,200,185,0.2)]"
    : "border-2 border-[#D13639]/80 shadow-[0_0_8px_rgba(209,54,57,0.25)]";

  return (
    <div className={`relative shrink-0 ${sz.box}`}>
      <div
        className={`w-full h-full rounded-full overflow-hidden bg-[#010A13] flex items-center justify-center ${ringClass}`}
      >
        {src && !failed ? (
          <img
            src={src}
            alt={champion}
            title={champion}
            onError={() => setFailed(true)}
            className={`w-full h-full object-cover scale-105 ${
              isDead ? "grayscale opacity-45" : ""
            }`}
          />
        ) : (
          <span className="font-lol-display font-bold text-xs text-[#C8AA6E] uppercase">
            {champion.slice(0, 2) || "?"}
          </span>
        )}

        {isDead && (
          <div className="absolute inset-0 rounded-full bg-black/55 flex items-center justify-center">
            <span className="font-mono text-[11px] font-bold text-[#FF6B6E] drop-shadow">
              {respawnSecs > 0 ? `${respawnSecs}` : "✕"}
            </span>
          </div>
        )}
      </div>

      {typeof level === "number" && level > 0 && (
        <span
          className={`absolute -bottom-1 -right-1 rounded-full bg-[#091428] border border-[#C89B3C] font-mono font-bold text-[#F0E6D2] flex items-center justify-center leading-none shadow ${sz.badge}`}
        >
          {level}
        </span>
      )}
    </div>
  );
};
