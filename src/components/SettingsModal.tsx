import React, { useState } from "react";
import { Globe, Save, X } from "lucide-react";
import { TTS_VOICE_OPTIONS, type AppConfig } from "../types";
import { getUiStrings } from "../i18n";

interface SettingsModalProps {
  config: AppConfig;
  detectedGameLanguage?: string;
  onSave: (cfg: AppConfig) => void;
  onClose: () => void;
}

const AVAILABLE_MODELS = [
  "gemini-4-hydrogen-low",
  "gemini-4-hydrogen-medium",
  "gemini-4-carbon-low",
  "gemini-4-neon-low",
];

const INSIGHT_MODELS = [
  { id: "gemini-4-carbon-high", label: "Gemini 4 Carbon (High · Recommended)" },
  { id: "gemini-4-carbon-medium", label: "Gemini 4 Carbon (Medium)" },
  { id: "gemini-4-neon-medium", label: "Gemini 4 Neon (Medium)" },
  { id: "gemini-4-neon-high", label: "Gemini 4 Neon (High)" },
  { id: "gemini-4-hydrogen-high", label: "Gemini 4 Hydrogen (High)" },
  { id: "claude-sonnet-5-5-medium", label: "Claude Sonnet 5.5 (Medium)" },
  { id: "claude-sonnet-5-5-high", label: "Claude Sonnet 5.5 (High)" },
];

export const SettingsModal: React.FC<SettingsModalProps> = ({
  config,
  detectedGameLanguage = "en",
  onSave,
  onClose,
}) => {
  const [form, setForm] = useState<AppConfig>(config);
  const t = getUiStrings(form.uiLanguage);

  const detectedLabel =
    detectedGameLanguage === "vi" ? "Tiếng Việt (vi_VN)" : "English (en_US)";

  const filteredVoices = TTS_VOICE_OPTIONS.filter(
    (v) => v.lang === (form.ttsLanguage === "en" ? "en" : "vi")
  );

  const handleChangeTtsLanguage = (nextLang: string) => {
    const matching = TTS_VOICE_OPTIONS.filter((v) => v.lang === nextLang);
    const currentStillMatches = matching.some(
      (v) => v.id === form.ttsProvider
    );
    setForm({
      ...form,
      ttsLanguage: nextLang,
      ttsProvider: currentStillMatches
        ? form.ttsProvider
        : nextLang === "en"
        ? "edge_en_brian"
        : "edge_vi_male",
    });
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/80 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="w-full max-w-xl hex-panel-gold overflow-hidden flex flex-col max-h-[90vh]">
        <div className="flex items-center justify-between px-5 py-3.5 bg-[#050C17] border-b border-[#785A28]/70 shrink-0">
          <h2 className="font-lol-display text-sm font-bold uppercase tracking-[0.12em] text-[#F0E6D2]">
            {t.settingsTitle}
          </h2>
          <button
            onClick={onClose}
            className="hex-btn p-1 text-[#A09B8C] hover:text-[#F0E6D2]"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-4 text-xs overflow-y-auto flex-1">
          {/* Language Settings Section */}
          <div className="rounded-[2px] bg-[#061020] border border-[#C89B3C]/50 p-3.5 space-y-3">
            <div className="flex items-center justify-between">
              <span className="font-lol-display text-xs font-bold uppercase tracking-wider text-[#C89B3C] flex items-center gap-1.5">
                <Globe className="w-3.5 h-3.5 text-[#0AC8B9]" /> {t.sectionLanguages}
              </span>
              <span className="text-[10px] font-mono text-[#CDFAFA] bg-[#071C28] border border-[#0AC8B9]/40 px-2 py-0.5 rounded-[2px]">
                {t.detectedBadge} {detectedLabel}
              </span>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
              <div>
                <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
                  {t.uiLangLabel}
                </label>
                <select
                  value={form.uiLanguage || "vi"}
                  onChange={(e) =>
                    setForm({ ...form, uiLanguage: e.target.value })
                  }
                  className="hex-select w-full px-2.5 py-2"
                >
                  <option value="vi">Tiếng Việt</option>
                  <option value="en">English</option>
                </select>
              </div>

              <div>
                <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
                  {t.gameLangLabel}
                </label>
                <select
                  value={form.gameLanguage || "auto"}
                  onChange={(e) =>
                    setForm({ ...form, gameLanguage: e.target.value })
                  }
                  className="hex-select w-full px-2.5 py-2"
                >
                  <option value="auto">
                    {t.gameLangAuto} ({detectedGameLanguage.toUpperCase()})
                  </option>
                  <option value="en">English</option>
                  <option value="vi">Tiếng Việt</option>
                </select>
              </div>

              <div>
                <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
                  {t.ttsLangLabel}
                </label>
                <select
                  value={form.ttsLanguage || "vi"}
                  onChange={(e) => handleChangeTtsLanguage(e.target.value)}
                  className="hex-select w-full px-2.5 py-2"
                >
                  <option value="vi">Tiếng Việt</option>
                  <option value="en">English</option>
                </select>
              </div>
            </div>
          </div>

          <div>
            <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
              In-Game Name
            </label>
            <input
              type="text"
              value={form.playerName}
              onChange={(e) => setForm({ ...form, playerName: e.target.value })}
              className="hex-input w-full px-3 py-2"
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
                Strat Model (1 Conv / Match)
              </label>
              <select
                value={form.stratModel}
                onChange={(e) =>
                  setForm({ ...form, stratModel: e.target.value })
                }
                className="hex-select w-full px-3 py-2"
              >
                {AVAILABLE_MODELS.map((m) => (
                  <option key={m} value={m}>
                    {m}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
                Vision Model (Fast Stateless)
              </label>
              <select
                value={form.visionModel}
                onChange={(e) =>
                  setForm({ ...form, visionModel: e.target.value })
                }
                className="hex-select w-full px-3 py-2"
              >
                {AVAILABLE_MODELS.map((m) => (
                  <option key={m} value={m}>
                    {m}
                  </option>
                ))}
              </select>
            </div>
          </div>

          <div>
            <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
              Post-Match AI Insight Model
            </label>
            <select
              value={form.insightModel || "gemini-4-carbon-high"}
              onChange={(e) =>
                setForm({ ...form, insightModel: e.target.value })
              }
              className="hex-select w-full px-3 py-2"
            >
              {INSIGHT_MODELS.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.label}
                </option>
              ))}
            </select>
          </div>

          <div className="grid grid-cols-3 gap-3">
            <div className="col-span-2">
              <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
                {t.ttsVoiceLabel}
              </label>
              <select
                value={form.ttsProvider || "edge_vi_male"}
                onChange={(e) =>
                  setForm({ ...form, ttsProvider: e.target.value })
                }
                className="hex-select w-full px-3 py-2"
              >
                {filteredVoices.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.label}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
                {t.ttsSpeedLabel} ({form.ttsRate >= 0 ? `+${form.ttsRate * 10}%` : `${form.ttsRate * 10}%`})
              </label>
              <input
                type="range"
                min={-3}
                max={5}
                step={1}
                value={form.ttsRate}
                onChange={(e) =>
                  setForm({ ...form, ttsRate: Number(e.target.value) })
                }
                className="w-full accent-[#C89B3C] mt-2"
              />
            </div>
          </div>

          <div className="grid grid-cols-3 gap-3">
            <div>
              <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
                Strat Periodic (s)
              </label>
              <input
                type="number"
                min={5}
                max={60}
                value={form.periodicStratSecs}
                onChange={(e) =>
                  setForm({
                    ...form,
                    periodicStratSecs: Number(e.target.value) || 15,
                  })
                }
                className="hex-input w-full px-3 py-2"
              />
            </div>
            <div>
              <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
                Minimap Loop (s)
              </label>
              <input
                type="number"
                min={4}
                max={30}
                value={form.minimapIntervalSecs}
                onChange={(e) =>
                  setForm({
                    ...form,
                    minimapIntervalSecs: Number(e.target.value) || 8,
                  })
                }
                className="hex-input w-full px-3 py-2"
              />
            </div>
            <div>
              <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
                TAB Prompt (s)
              </label>
              <input
                type="number"
                min={0}
                max={300}
                value={form.tabPromptIntervalSecs}
                onChange={(e) =>
                  setForm({
                    ...form,
                    tabPromptIntervalSecs: Number(e.target.value) || 0,
                  })
                }
                className="hex-input w-full px-3 py-2"
              />
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
            <label className="flex items-center gap-2 text-[#F0E6D2] cursor-pointer">
              <input
                type="checkbox"
                checked={form.ttsEnabled}
                onChange={(e) =>
                  setForm({ ...form, ttsEnabled: e.target.checked })
                }
                className="accent-[#C89B3C]"
              />
              {t.enableTts}
            </label>

            <label className="flex items-center gap-2 text-[#F0E6D2] cursor-pointer">
              <input
                type="checkbox"
                checked={form.visionEnabled}
                onChange={(e) =>
                  setForm({ ...form, visionEnabled: e.target.checked })
                }
                className="accent-[#C89B3C]"
              />
              {t.enableVision}
            </label>

            <label className="flex items-center gap-2 text-[#F0E6D2] cursor-pointer">
              <input
                type="checkbox"
                checked={form.overlayEnabled}
                onChange={(e) =>
                  setForm({ ...form, overlayEnabled: e.target.checked })
                }
                className="accent-[#C89B3C]"
              />
              {t.enableOverlay}
            </label>
          </div>
        </div>

        <div className="flex justify-end gap-2 px-5 py-3 bg-[#050C17] border-t border-[#785A28]/70 shrink-0">
          <button
            onClick={onClose}
            className="hex-btn px-3.5 py-1.5 text-xs uppercase tracking-wider"
          >
            {t.cancel}
          </button>
          <button
            onClick={() => onSave(form)}
            className="hex-btn-gold flex items-center gap-1.5 px-4 py-1.5 text-xs uppercase tracking-wider"
          >
            <Save className="w-3.5 h-3.5" /> {t.save}
          </button>
        </div>
      </div>
    </div>
  );
};
