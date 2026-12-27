import React, { useMemo, useState } from "react";
import { KeyStat } from "../types";
import { formatNumber } from "../utils";

interface KeyboardHeatmapProps {
  keys: KeyStat[];
}

interface KeyDef {
  id: string;
  label: string;
  w?: number; // flex weight
}

// Turkish Q minimal layout
const ROWS: KeyDef[][] = [
  [
    { id: "Esc", label: "Esc", w: 1.2 },
    { id: "1", label: "1" },
    { id: "2", label: "2" },
    { id: "3", label: "3" },
    { id: "4", label: "4" },
    { id: "5", label: "5" },
    { id: "6", label: "6" },
    { id: "7", label: "7" },
    { id: "8", label: "8" },
    { id: "9", label: "9" },
    { id: "0", label: "0" },
    { id: "-", label: "-" },
    { id: "Backspace", label: "⌫", w: 1.8 },
  ],
  [
    { id: "Tab", label: "Tab", w: 1.5 },
    { id: "Q", label: "Q" },
    { id: "W", label: "W" },
    { id: "E", label: "E" },
    { id: "R", label: "R" },
    { id: "T", label: "T" },
    { id: "Y", label: "Y" },
    { id: "U", label: "U" },
    { id: "I", label: "I" },
    { id: "O", label: "O" },
    { id: "P", label: "P" },
    { id: "Ğ", label: "Ğ" },
    { id: "Ü", label: "Ü" },
  ],
  [
    { id: "CapsLock", label: "Caps", w: 1.75 },
    { id: "A", label: "A" },
    { id: "S", label: "S" },
    { id: "D", label: "D" },
    { id: "F", label: "F" },
    { id: "G", label: "G" },
    { id: "H", label: "H" },
    { id: "J", label: "J" },
    { id: "K", label: "K" },
    { id: "L", label: "L" },
    { id: "Ş", label: "Ş" },
    { id: "İ", label: "İ" },
    { id: "Enter", label: "↵", w: 1.75 },
  ],
  [
    { id: "Shift", label: "Shift", w: 2.1 },
    { id: "Z", label: "Z" },
    { id: "X", label: "X" },
    { id: "C", label: "C" },
    { id: "V", label: "V" },
    { id: "B", label: "B" },
    { id: "N", label: "N" },
    { id: "M", label: "M" },
    { id: "Ö", label: "Ö" },
    { id: "Ç", label: "Ç" },
    { id: ".", label: "." },
    { id: "RShift", label: "Shift", w: 1.9 },
  ],
  [
    { id: "Ctrl", label: "Ctrl", w: 1.4 },
    { id: "Win", label: "Win", w: 1.2 },
    { id: "Alt", label: "Alt", w: 1.2 },
    { id: "Space", label: "Boşluk", w: 5.6 },
    { id: "AltGr", label: "AltGr", w: 1.3 },
    { id: "RCtrl", label: "Ctrl", w: 1.3 },
    { id: "Left", label: "←", w: 0.9 },
    { id: "Up", label: "↑", w: 0.9 },
    { id: "Down", label: "↓", w: 0.9 },
    { id: "Right", label: "→", w: 0.9 },
  ],
];

export const KeyboardHeatmap: React.FC<KeyboardHeatmapProps> = ({ keys }) => {
  const [selected, setSelected] = useState<KeyStat | null>(null);

  const { map, maxCount } = useMemo(() => {
    const m = new Map<string, KeyStat>();
    let max = 0;
    for (const k of keys) {
      m.set(k.key_name.toLowerCase(), k);
      if (k.count > max) max = k.count;
    }
    return { map: m, maxCount: max };
  }, [keys]);

  const intensityClass = (count: number) => {
    if (count === 0 || maxCount === 0) {
      return "bg-neutral-100 text-neutral-500 border-neutral-200 dark:bg-neutral-900 dark:text-neutral-500 dark:border-neutral-800";
    }
    const r = count / maxCount;
    if (r > 0.7) {
      return "bg-neutral-900 text-white border-neutral-900 dark:bg-neutral-100 dark:text-neutral-950 dark:border-neutral-100";
    }
    if (r > 0.42) {
      return "bg-neutral-700 text-white border-neutral-700 dark:bg-neutral-300 dark:text-neutral-950 dark:border-neutral-300";
    }
    if (r > 0.2) {
      return "bg-neutral-400/70 text-neutral-950 border-neutral-400/70 dark:bg-neutral-600 dark:text-neutral-100 dark:border-neutral-600";
    }
    return "bg-neutral-200 text-neutral-800 border-neutral-300/80 dark:bg-neutral-800 dark:text-neutral-200 dark:border-neutral-700";
  };

  return (
    <div className="space-y-3">
      <div className="flex flex-col gap-1.5 overflow-x-auto pb-1">
        {ROWS.map((row, ri) => (
          <div key={ri} className="flex min-w-[660px] gap-1.5">
            {row.map((k) => {
              const stat = map.get(k.id.toLowerCase());
              const count = stat?.count ?? 0;
              return (
                <button
                  key={k.id}
                  type="button"
                  onMouseEnter={() =>
                    setSelected(
                      stat ?? { key_name: k.label, count: 0, share: 0 }
                    )
                  }
                  onMouseLeave={() => setSelected(null)}
                  style={{ flex: k.w ?? 1 }}
                  className={`flex h-11 flex-col items-center justify-center rounded-md border text-[11px] font-medium transition-colors ${intensityClass(
                    count
                  )}`}
                >
                  <span className="leading-none">{k.label}</span>
                  {count > 0 && (
                    <span className="mt-0.5 text-[9px] opacity-75 tabular-nums">
                      {count >= 1000
                        ? `${(count / 1000).toFixed(1)}k`
                        : count}
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        ))}
      </div>

      <div className="flex items-center justify-between text-xs text-neutral-500 dark:text-neutral-400">
        <div className="h-4">
          {selected ? (
            <span>
              <strong className="font-semibold text-neutral-900 dark:text-neutral-100">
                {selected.key_name}
              </strong>
              {" · "}
              <span className="tabular-nums">
                {formatNumber(selected.count)} basım
              </span>
              {selected.share > 0 && (
                <span className="tabular-nums">
                  {" "}
                  (%{selected.share.toFixed(1)})
                </span>
              )}
            </span>
          ) : (
            <span>Detay görmek için bir tuşun üzerine gelin</span>
          )}
        </div>
        <div className="flex items-center gap-1.5 text-[11px]">
          <span>Az</span>
          <span className="h-2.5 w-2.5 rounded-[2px] bg-neutral-100 border border-neutral-200 dark:bg-neutral-900 dark:border-neutral-800" />
          <span className="h-2.5 w-2.5 rounded-[2px] bg-neutral-200 dark:bg-neutral-800" />
          <span className="h-2.5 w-2.5 rounded-[2px] bg-neutral-400/70 dark:bg-neutral-600" />
          <span className="h-2.5 w-2.5 rounded-[2px] bg-neutral-700 dark:bg-neutral-300" />
          <span className="h-2.5 w-2.5 rounded-[2px] bg-neutral-900 dark:bg-neutral-100" />
          <span>Çok</span>
        </div>
      </div>
    </div>
  );
};
