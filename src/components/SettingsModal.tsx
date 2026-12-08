import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Cpu, Globe, Keyboard, Mic, RefreshCw, Save, X } from "lucide-react";
import { TTS_VOICE_OPTIONS, type AgyModelOption, type AppConfig } from "../types";
import { getUiStrings } from "../i18n";

const PTT_PRESETS: Array<{ id: string; label: string }> = [
  { id: "mouse3", label: "Mouse 3" },
  { id: "mouse4", label: "Mouse 4" },
  { id: "mouse5", label: "Mouse 5" },
  { id: "v", label: "V" },
  { id: "t", label: "T" },
  { id: "capslock", label: "CapsLock" },
  { id: "backquote", label: "~" },
];

function formatPttKey(key: string): string {
  switch ((key || "mouse3").toLowerCase()) {
    case "mouse3":
      return "Mouse 3 (Middle Click)";
    case "mouse4":
      return "Mouse 4 (Back)";
    case "mouse5":
      return "Mouse 5 (Forward)";
    case "backquote":
      return "~ (Tilde)";
    case "capslock":
      return "CapsLock";
    default:
      return key.toUpperCase();
  }
}

interface SettingsModalProps {
  config: AppConfig;
  detectedGameLanguage?: string;
  onSave: (cfg: AppConfig) => void;
  onClose: () => void;
}

const FALLBACK_AGY_MODELS: AgyModelOption[] = [
  { id: "gemini-4-hydrogen-low", label: "Gemini 4 Hydrogen (Low)" },
  { id: "gemini-4-hydrogen-medium", label: "Gemini 4 Hydrogen (Medium)" },
  { id: "gemini-4-hydrogen-high", label: "Gemini 4 Hydrogen (High)" },
  { id: "gemini-4-hydrogen-xhigh", label: "Gemini 4 Hydrogen (XHigh)" },
  { id: "gemini-4-carbon-low", label: "Gemini 4 Carbon (Low)" },
  { id: "gemini-4-carbon-medium", label: "Gemini 4 Carbon (Medium)" },
  { id: "gemini-4-carbon-high", label: "Gemini 4 Carbon (High)" },
  { id: "gemini-4-neon-low", label: "Gemini 4 Neon (Low)" },
  { id: "gemini-4-neon-medium", label: "Gemini 4 Neon (Medium)" },
  { id: "gemini-4-neon-high", label: "Gemini 4 Neon (High)" },
  { id: "gemini-4-neon-xhigh", label: "Gemini 4 Neon (XHigh)" },
  { id: "gemini-pro-orchestrator-neon", label: "Orchestrator (Neon)" },
  { id: "gemini-pro-orchestrator", label: "Orchestrator (Carbon)" },
  { id: "gemini-pro-orchestrator-argon", label: "Orchestrator (Argon)" },
  { id: "claude-sonnet-5-5-low", label: "Claude Sonnet 5.5 (Low)" },
  { id: "claude-sonnet-5-5-medium", label: "Claude Sonnet 5.5 (Medium)" },
  { id: "claude-sonnet-5-5-high", label: "Claude Sonnet 5.5 (High)" },
  { id: "claude-opus-5-5-low", label: "Claude Opus 5.5 (Low)" },
  { id: "claude-opus-5-5-medium", label: "Claude Opus 5.5 (Medium)" },
  { id: "claude-opus-5-5-high", label: "Claude Opus 5.5 (High)" },
];

export const SettingsModal: React.FC<SettingsModalProps> = ({
  config,
  detectedGameLanguage = "en",
  onSave,
  onClose,
}) => {
  const [form, setForm] = useState<AppConfig>({
    ...config,
    champSelectModel: config.champSelectModel || "gemini-4-hydrogen-low",
  });
  const [capturingPtt, setCapturingPtt] = useState(false);
  const [agyModels, setAgyModels] = useState<AgyModelOption[]>(FALLBACK_AGY_MODELS);
  const [loadingModels, setLoadingModels] = useState(false);
  const t = getUiStrings(form.uiLanguage);

  const loadModels = async (forceRefresh = false) => {
    setLoadingModels(true);
    try {
      const list = await invoke<AgyModelOption[]>("list_agy_models", {
        forceRefresh,
      });
      if (Array.isArray(list) && list.length > 0) {
        setAgyModels(list);
      }
    } catch {
      // Keep fallback models
    } finally {
      setLoadingModels(false);
    }
  };

  useEffect(() => {
    loadModels(false);
  }, []);

  const optionsWithCurrent = (currentId: string): AgyModelOption[] => {
    if (!currentId || agyModels.some((m) => m.id === currentId)) {
      return agyModels;
    }
    return [{ id: currentId, label: currentId }, ...agyModels];
  };

  const handleCapturePtt = async () => {
    if (capturingPtt) return;
    setCapturingPtt(true);
    try {
      const bound = await invoke<string | null>("capture_ptt_key");
      if (bound) {
        setForm((prev) => ({ ...prev, voicePttKey: bound }));
      }
    } catch {
      // ignore cancelled/error
    } finally {
      setCapturingPtt(false);
    }
  };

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

          {/* Voice Push-to-Talk Settings */}
          <div className="rounded-[2px] bg-[#061020] border border-[#0AC8B9]/45 p-3.5 space-y-2.5">
            <div className="flex items-center justify-between gap-2">
              <span className="font-lol-display text-xs font-bold uppercase tracking-wider text-[#0AC8B9] flex items-center gap-1.5">
                <Mic className="w-3.5 h-3.5 text-[#C89B3C]" /> {t.sectionVoice}
              </span>
              <label className="flex items-center gap-2 text-[#F0E6D2] cursor-pointer text-[11px]">
                <input
                  type="checkbox"
                  checked={form.voiceEnabled ?? true}
                  onChange={(e) =>
                    setForm({ ...form, voiceEnabled: e.target.checked })
                  }
                  className="accent-[#0AC8B9]"
                />
                {t.enableVoice}
              </label>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <span className="text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mr-1">
                {t.pttKeyLabel}:
              </span>
              <button
                type="button"
                onClick={handleCapturePtt}
                className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-[2px] border font-mono text-xs font-bold transition cursor-pointer ${
                  capturingPtt
                    ? "bg-[#3B1016] border-[#D13639] text-[#FFD0D2] animate-pulse"
                    : "bg-[#091428] border-[#C89B3C] text-[#F0E6D2] hover:bg-[#13223F]"
                }`}
              >
                <Keyboard className="w-3.5 h-3.5 text-[#C89B3C]" />
                {capturingPtt
                  ? t.pressKeyToBind
                  : `${formatPttKey(form.voicePttKey || "mouse3")} · ${t.clickToBind}`}
              </button>
            </div>

            <div className="flex flex-wrap items-center gap-1.5">
              {PTT_PRESETS.map((preset) => {
                const active =
                  (form.voicePttKey || "mouse3").toLowerCase() === preset.id;
                return (
                  <button
                    key={preset.id}
                    type="button"
                    onClick={() =>
                      setForm({ ...form, voicePttKey: preset.id })
                    }
                    className={`px-2 py-0.5 rounded-[2px] border text-[10px] font-mono cursor-pointer transition ${
                      active
                        ? "bg-[#0AC8B9]/20 border-[#0AC8B9] text-[#CDFAFA] font-bold"
                        : "bg-[#010A13] border-[#463714] text-[#A09B8C] hover:text-[#F0E6D2] hover:border-[#785A28]"
                    }`}
                  >
                    {preset.label}
                  </button>
                );
              })}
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

          {/* Antigravity AI Models per LLM Task */}
          <div className="rounded-[2px] bg-[#061020] border border-[#C89B3C]/45 p-3.5 space-y-3">
            <div className="flex items-center justify-between gap-2">
              <span className="font-lol-display text-xs font-bold uppercase tracking-wider text-[#C89B3C] flex items-center gap-1.5">
                <Cpu className="w-3.5 h-3.5 text-[#0AC8B9]" /> {t.sectionModels}
              </span>
              <div className="flex items-center gap-2">
                <span className="text-[10px] font-mono text-[#CDFAFA] bg-[#071C28] border border-[#0AC8B9]/40 px-2 py-0.5 rounded-[2px]">
                  {agyModels.length} {t.modelsLoadedCount}
                </span>
                <button
                  type="button"
                  onClick={() => loadModels(true)}
                  disabled={loadingModels}
                  className="hex-btn flex items-center gap-1 px-2 py-0.5 text-[10px] font-semibold uppercase"
                >
                  <RefreshCw
                    className={`w-3 h-3 text-[#C89B3C] ${
                      loadingModels ? "animate-spin" : ""
                    }`}
                  />
                  {t.refreshModelsBtn}
                </button>
              </div>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div>
                <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
                  {t.stratModelLabel}
                </label>
                <select
                  value={form.stratModel}
                  title={form.stratModel}
                  onChange={(e) =>
                    setForm({ ...form, stratModel: e.target.value })
                  }
                  className="hex-select w-full px-3 py-2"
                >
                  {optionsWithCurrent(form.stratModel).map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                </select>
              </div>

              <div>
                <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
                  {t.visionModelLabel}
                </label>
                <select
                  value={form.visionModel}
                  title={form.visionModel}
                  onChange={(e) =>
                    setForm({ ...form, visionModel: e.target.value })
                  }
                  className="hex-select w-full px-3 py-2"
                >
                  {optionsWithCurrent(form.visionModel).map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                </select>
              </div>

              <div>
                <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
                  {t.champSelectModelLabel}
                </label>
                <select
                  value={form.champSelectModel || "gemini-4-hydrogen-low"}
                  title={form.champSelectModel}
                  onChange={(e) =>
                    setForm({ ...form, champSelectModel: e.target.value })
                  }
                  className="hex-select w-full px-3 py-2"
                >
                  {optionsWithCurrent(
                    form.champSelectModel || "gemini-4-hydrogen-low"
                  ).map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                </select>
              </div>

              <div>
                <label className="block text-[#C8AA6E] font-semibold uppercase tracking-wider text-[10px] mb-1">
                  {t.insightModelLabel}
                </label>
                <select
                  value={form.insightModel || "gemini-4-neon-xhigh"}
                  title={form.insightModel}
                  onChange={(e) =>
                    setForm({ ...form, insightModel: e.target.value })
                  }
                  className="hex-select w-full px-3 py-2"
                >
                  {optionsWithCurrent(
                    form.insightModel || "gemini-4-neon-xhigh"
                  ).map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                </select>
              </div>
            </div>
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

          <div className="pt-1 border-t border-[#463714]/60">
            <label className="flex items-center gap-2 text-[#CDFAFA] cursor-pointer text-[11px]">
              <input
                type="checkbox"
                checked={form.overlayPeekOnNewQuest ?? true}
                onChange={(e) =>
                  setForm({
                    ...form,
                    overlayPeekOnNewQuest: e.target.checked,
                  })
                }
                className="accent-[#0AC8B9]"
              />
              {t.enableOverlayPeek}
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
