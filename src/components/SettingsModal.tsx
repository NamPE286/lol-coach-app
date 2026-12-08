import React, { useState } from "react";
import { X, Save } from "lucide-react";
import type { AppConfig } from "../types";

interface SettingsModalProps {
  config: AppConfig;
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
  { id: "gemini-4-carbon-high", label: "Gemini 4 Carbon (High · Khuyên dùng)" },
  { id: "gemini-4-carbon-medium", label: "Gemini 4 Carbon (Medium)" },
  { id: "gemini-4-neon-medium", label: "Gemini 4 Neon (Medium)" },
  { id: "gemini-4-neon-high", label: "Gemini 4 Neon (High)" },
  { id: "gemini-4-hydrogen-high", label: "Gemini 4 Hydrogen (High)" },
  { id: "claude-sonnet-5-5-medium", label: "Claude Sonnet 5.5 (Medium)" },
  { id: "claude-sonnet-5-5-high", label: "Claude Sonnet 5.5 (High)" },
];

const TTS_PROVIDERS = [
  {
    id: "edge_vi_female",
    label: "Edge Neural VI — Hoài My (Nữ, tự nhiên, ~250ms)",
  },
  {
    id: "edge_vi_male",
    label: "Edge Neural VI — Nam Minh (Nam, rõ ràng, ~250ms)",
  },
  {
    id: "sapi_en",
    label: "Windows SAPI5 Offline (Tiếng Anh, <50ms)",
  },
];

export const SettingsModal: React.FC<SettingsModalProps> = ({
  config,
  onSave,
  onClose,
}) => {
  const [form, setForm] = useState<AppConfig>(config);

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="w-full max-w-lg rounded-2xl bg-[#111827] border border-[#25314d] shadow-2xl overflow-hidden">
        <div className="flex items-center justify-between px-5 py-3.5 bg-[#161f33] border-b border-[#25314d]">
          <h2 className="text-sm font-bold text-[#f0e6d2]">Coach Settings</h2>
          <button
            onClick={onClose}
            className="p-1 rounded-lg hover:bg-slate-700/50 text-slate-400 hover:text-white"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-4 text-xs">
          <div>
            <label className="block text-slate-300 font-semibold mb-1">
              In-Game Name
            </label>
            <input
              type="text"
              value={form.playerName}
              onChange={(e) => setForm({ ...form, playerName: e.target.value })}
              className="w-full px-3 py-2 rounded-lg bg-[#0a0e17] border border-[#25314d] text-slate-100 focus:outline-none focus:border-[#c8aa6e]"
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-slate-300 font-semibold mb-1">
                Strat Model (1 Conv / Match)
              </label>
              <select
                value={form.stratModel}
                onChange={(e) =>
                  setForm({ ...form, stratModel: e.target.value })
                }
                className="w-full px-3 py-2 rounded-lg bg-[#0a0e17] border border-[#25314d] text-slate-100"
              >
                {AVAILABLE_MODELS.map((m) => (
                  <option key={m} value={m}>
                    {m}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-slate-300 font-semibold mb-1">
                Vision Model (Fast Stateless)
              </label>
              <select
                value={form.visionModel}
                onChange={(e) =>
                  setForm({ ...form, visionModel: e.target.value })
                }
                className="w-full px-3 py-2 rounded-lg bg-[#0a0e17] border border-[#25314d] text-slate-100"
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
            <label className="block text-slate-300 font-semibold mb-1">
              Post-Match AI Insight Model (Trung bình cao)
            </label>
            <select
              value={form.insightModel || "gemini-4-carbon-high"}
              onChange={(e) =>
                setForm({ ...form, insightModel: e.target.value })
              }
              className="w-full px-3 py-2 rounded-lg bg-[#0a0e17] border border-[#25314d] text-slate-100"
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
              <label className="block text-slate-300 font-semibold mb-1">
                TTS Voice / Engine
              </label>
              <select
                value={form.ttsProvider || "edge_vi_female"}
                onChange={(e) =>
                  setForm({ ...form, ttsProvider: e.target.value })
                }
                className="w-full px-3 py-2 rounded-lg bg-[#0a0e17] border border-[#25314d] text-slate-100"
              >
                {TTS_PROVIDERS.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.label}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-slate-300 font-semibold mb-1">
                TTS Speed ({form.ttsRate >= 0 ? `+${form.ttsRate * 10}%` : `${form.ttsRate * 10}%`})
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
                className="w-full accent-[#c8aa6e] mt-2"
              />
            </div>
          </div>

          <div className="grid grid-cols-3 gap-3">
            <div>
              <label className="block text-slate-300 font-semibold mb-1">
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
                className="w-full px-3 py-2 rounded-lg bg-[#0a0e17] border border-[#25314d] text-slate-100"
              />
            </div>
            <div>
              <label className="block text-slate-300 font-semibold mb-1">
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
                className="w-full px-3 py-2 rounded-lg bg-[#0a0e17] border border-[#25314d] text-slate-100"
              />
            </div>
            <div>
              <label className="block text-slate-300 font-semibold mb-1">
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
                className="w-full px-3 py-2 rounded-lg bg-[#0a0e17] border border-[#25314d] text-slate-100"
              />
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
            <label className="flex items-center gap-2 text-slate-200 cursor-pointer">
              <input
                type="checkbox"
                checked={form.ttsEnabled}
                onChange={(e) =>
                  setForm({ ...form, ttsEnabled: e.target.checked })
                }
                className="accent-[#c8aa6e]"
              />
              Enable TTS (No Beeps)
            </label>

            <label className="flex items-center gap-2 text-slate-200 cursor-pointer">
              <input
                type="checkbox"
                checked={form.visionEnabled}
                onChange={(e) =>
                  setForm({ ...form, visionEnabled: e.target.checked })
                }
                className="accent-[#c8aa6e]"
              />
              Minimap 1/4 + TAB Vision
            </label>

            <label className="flex items-center gap-2 text-slate-200 cursor-pointer">
              <input
                type="checkbox"
                checked={form.overlayEnabled}
                onChange={(e) =>
                  setForm({ ...form, overlayEnabled: e.target.checked })
                }
                className="accent-[#c8aa6e]"
              />
              In-Game Overlay
            </label>
          </div>
        </div>

        <div className="flex justify-end gap-2 px-5 py-3 bg-[#161f33] border-t border-[#25314d]">
          <button
            onClick={onClose}
            className="px-3 py-1.5 rounded-lg border border-[#25314d] text-slate-300 hover:text-white text-xs"
          >
            Cancel
          </button>
          <button
            onClick={() => onSave(form)}
            className="flex items-center gap-1.5 px-4 py-1.5 rounded-lg bg-[#c8aa6e] hover:bg-[#d8bc82] text-[#0a0e17] font-bold text-xs"
          >
            <Save className="w-3.5 h-3.5" /> Save
          </button>
        </div>
      </div>
    </div>
  );
};
