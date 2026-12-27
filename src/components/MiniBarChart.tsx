import React, { useState } from "react";

export interface BarDatum {
  label: string;
  value: number;
  tooltip: string;
  secondaryValue?: number;
}

interface MiniBarChartProps {
  data: BarDatum[];
  height?: number;
  barClass?: string;
  secondaryBarClass?: string;
  emptyText?: string;
}

export const MiniBarChart: React.FC<MiniBarChartProps> = ({
  data,
  height = 172,
  barClass = "bg-neutral-900 dark:bg-neutral-100",
  secondaryBarClass = "bg-neutral-300 dark:bg-neutral-700",
  emptyText = "Henüz veri yok",
}) => {
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);

  const maxVal = Math.max(
    1,
    ...data.map((d) => d.value + (d.secondaryValue ?? 0))
  );
  const hasAny = data.some((d) => d.value > 0 || (d.secondaryValue ?? 0) > 0);

  const showEvery = data.length > 20 ? 3 : data.length > 10 ? 2 : 1;

  return (
    <div className="relative w-full select-none">
      {!hasAny && (
        <div
          className="absolute inset-0 flex items-center justify-center text-xs text-neutral-400"
          style={{ height }}
        >
          {emptyText}
        </div>
      )}

      <div
        className="flex items-end gap-1"
        style={{ height }}
        onMouseLeave={() => setHoverIdx(null)}
      >
        {data.map((d, idx) => {
          const total = d.value + (d.secondaryValue ?? 0);
          const pct = hasAny ? (d.value / maxVal) * 100 : 0;
          const secPct =
            hasAny && d.secondaryValue ? (d.secondaryValue / maxVal) * 100 : 0;
          const isHovered = hoverIdx === idx;

          return (
            <div
              key={`${d.label}-${idx}`}
              className="group relative flex h-full flex-1 flex-col items-center justify-end"
              onMouseEnter={() => setHoverIdx(idx)}
            >
              {isHovered && (
                <div className="pointer-events-none absolute -top-1 left-1/2 z-20 -translate-x-1/2 -translate-y-full whitespace-nowrap rounded-md border border-neutral-200 bg-white px-2.5 py-1.5 text-[11px] font-medium text-neutral-800 shadow-sm dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200">
                  {d.tooltip}
                </div>
              )}

              <div className="flex w-full max-w-[26px] flex-col justify-end overflow-hidden rounded-t-[3px] transition-opacity">
                {secPct > 0 && (
                  <div
                    className={`${secondaryBarClass} w-full transition-all duration-300 ${
                      isHovered ? "opacity-100" : "opacity-80"
                    }`}
                    style={{ height: `${Math.max(secPct, 1.5)}%` }}
                  />
                )}
                <div
                  className={`${barClass} w-full transition-all duration-300 ${
                    total === 0
                      ? "bg-neutral-200/70 dark:bg-neutral-800/70"
                      : isHovered
                        ? "opacity-100"
                        : "opacity-85"
                  }`}
                  style={{
                    height:
                      total === 0
                        ? "2px"
                        : `${Math.max(pct, d.value > 0 ? 2 : 0)}%`,
                  }}
                />
              </div>
            </div>
          );
        })}
      </div>

      <div className="mt-2 flex items-center gap-1 border-t border-neutral-200/80 pt-2 dark:border-neutral-800/80">
        {data.map((d, idx) => (
          <div
            key={`lbl-${d.label}-${idx}`}
            className="flex-1 text-center text-[10px] text-neutral-400 tabular-nums"
          >
            {idx % showEvery === 0 ? d.label : ""}
          </div>
        ))}
      </div>
    </div>
  );
};
