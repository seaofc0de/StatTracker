import React, { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Activity,
  AppWindow,
  ArrowDown,
  ArrowUp,
  Download,
  Keyboard,
  Moon,
  MousePointerClick,
  Pause,
  Play,
  RotateCcw,
  Search,
  Settings,
  Sun,
  Trash2,
  Wifi,
  X,
} from "lucide-react";
import { DashboardStats, DateRange, TabId, TrackingStatus } from "./types";
import {
  formatBytes,
  formatDuration,
  formatNumber,
  formatSpeed,
  isTauriRuntime,
  shortDate,
} from "./utils";
import { MiniBarChart, BarDatum } from "./components/MiniBarChart";
import { KeyboardHeatmap } from "./components/KeyboardHeatmap";

const EMPTY_STATS: DashboardStats = {
  range: "today",
  start_date: "",
  end_date: "",
  active_seconds: 0,
  idle_seconds: 0,
  key_presses: 0,
  mouse_clicks: 0,
  scroll_ticks: 0,
  bytes_rx: 0,
  bytes_tx: 0,
  top_apps: [],
  top_keys: [],
  mouse_buttons: [],
  hourly: Array.from({ length: 24 }, (_, hour) => ({
    hour,
    active_seconds: 0,
    key_presses: 0,
    mouse_clicks: 0,
    bytes_rx: 0,
    bytes_tx: 0,
  })),
  daily: [],
};

const TABS: { id: TabId; label: string; icon: React.ReactNode }[] = [
  { id: "overview", label: "Genel", icon: <Activity className="h-3.5 w-3.5" /> },
  { id: "apps", label: "Uygulamalar", icon: <AppWindow className="h-3.5 w-3.5" /> },
  { id: "keyboard", label: "Klavye", icon: <Keyboard className="h-3.5 w-3.5" /> },
  { id: "network", label: "Ağ", icon: <Wifi className="h-3.5 w-3.5" /> },
];

const RANGES: { id: DateRange; label: string }[] = [
  { id: "today", label: "Bugün" },
  { id: "7d", label: "7 Gün" },
  { id: "30d", label: "30 Gün" },
  { id: "all", label: "Tümü" },
];

export default function App() {
  const [tab, setTab] = useState<TabId>("overview");
  const [range, setRange] = useState<DateRange>("today");
  const [stats, setStats] = useState<DashboardStats>(EMPTY_STATS);
  const [status, setStatus] = useState<TrackingStatus>({
    paused: false,
    is_idle: false,
    current_app: "",
    current_title: "",
    live_rx_bps: 0,
    live_tx_bps: 0,
    db_path: "",
  });
  const [dark, setDark] = useState<boolean>(() => {
    return localStorage.getItem("nabiz-theme") === "dark";
  });
  const [appSearch, setAppSearch] = useState("");
  const [keySearch, setKeySearch] = useState("");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [confirmClear, setConfirmClear] = useState(false);
  const [autostart, setAutostart] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
    localStorage.setItem("nabiz-theme", dark ? "dark" : "light");
  }, [dark]);

  const showToast = (msg: string) => {
    setToast(msg);
    setTimeout(() => setToast(null), 2500);
  };

  const fetchStats = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      const data = await invoke<DashboardStats>("get_dashboard_stats", { range });
      setStats(data);
    } catch {
      // ignore transient IPC error
    }
  }, [range]);

  const fetchStatus = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      const s = await invoke<TrackingStatus>("get_tracking_status");
      setStatus(s);
    } catch {
      // ignore
    }
  }, []);

  useEffect(() => {
    fetchStats();
    fetchStatus();
    if (isTauriRuntime()) {
      invoke<boolean>("get_autostart_enabled")
        .then(setAutostart)
        .catch(() => {});
    }
    const statsTimer = setInterval(fetchStats, 5000);
    const statusTimer = setInterval(fetchStatus, 1000);
    return () => {
      clearInterval(statsTimer);
      clearInterval(statusTimer);
    };
  }, [fetchStats, fetchStatus]);

  const toggleAutostart = async () => {
    if (!isTauriRuntime()) return;
    try {
      const next = await invoke<boolean>("set_autostart_enabled", {
        enabled: !autostart,
      });
      setAutostart(next);
      showToast(
        next
          ? "Windows açılışında otomatik başlatma açıldı"
          : "Otomatik başlatma kapatıldı"
      );
    } catch {
      showToast("Başlangıç ayarı değiştirilemedi");
    }
  };

  const togglePause = async () => {
    if (!isTauriRuntime()) {
      setStatus((prev) => ({ ...prev, paused: !prev.paused }));
      return;
    }
    const next = await invoke<TrackingStatus>("set_tracking_paused", {
      paused: !status.paused,
    });
    setStatus(next);
    showToast(next.paused ? "Takip duraklatıldı" : "Takip devam ediyor");
  };

  const handleExport = async () => {
    if (!isTauriRuntime()) return;
    try {
      const json = await invoke<string>("export_data_json");
      const blob = new Blob([json], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `nabiz-istatistik-${new Date().toISOString().slice(0, 10)}.json`;
      a.click();
      URL.revokeObjectURL(url);
      showToast("JSON dışa aktarıldı");
    } catch {
      showToast("Dışa aktarma başarısız");
    }
  };

  const handleClear = async () => {
    if (!isTauriRuntime()) return;
    await invoke("clear_all_data");
    setConfirmClear(false);
    setSettingsOpen(false);
    await fetchStats();
    showToast("Tüm veriler sıfırlandı");
  };

  const toggleAppBg = async (appName: string, currentlyEnabled: boolean) => {
    if (!isTauriRuntime()) return;
    try {
      await invoke("set_app_bg_tracking", {
        appName,
        enabled: !currentlyEnabled,
      });
      await fetchStats();
      showToast(
        !currentlyEnabled
          ? `${appName} artık arka planda da sayılacak`
          : `${appName} arka plan takibi kapatıldı`
      );
    } catch {
      showToast("Ayar güncellenemedi");
    }
  };

  const totalBytes = stats.bytes_rx + stats.bytes_tx;

  const activityChartData: BarDatum[] = useMemo(() => {
    if (range === "today") {
      return stats.hourly.map((h) => ({
        label: String(h.hour).padStart(2, "0"),
        value: h.active_seconds,
        tooltip: `${String(h.hour).padStart(2, "0")}:00 · ${formatDuration(h.active_seconds)} · ${formatNumber(h.key_presses)} tuş`,
      }));
    }
    return stats.daily.map((d) => ({
      label: shortDate(d.date),
      value: d.active_seconds,
      tooltip: `${shortDate(d.date)} · ${formatDuration(d.active_seconds)} · ${formatBytes(d.bytes_rx + d.bytes_tx)}`,
    }));
  }, [range, stats]);

  const networkChartData: BarDatum[] = useMemo(() => {
    if (range === "today") {
      return stats.hourly.map((h) => ({
        label: String(h.hour).padStart(2, "0"),
        value: h.bytes_rx,
        secondaryValue: h.bytes_tx,
        tooltip: `${String(h.hour).padStart(2, "0")}:00 · ↓ ${formatBytes(h.bytes_rx)}  ↑ ${formatBytes(h.bytes_tx)}`,
      }));
    }
    return stats.daily.map((d) => ({
      label: shortDate(d.date),
      value: d.bytes_rx,
      secondaryValue: d.bytes_tx,
      tooltip: `${shortDate(d.date)} · ↓ ${formatBytes(d.bytes_rx)}  ↑ ${formatBytes(d.bytes_tx)}`,
    }));
  }, [range, stats]);

  const filteredApps = useMemo(() => {
    const q = appSearch.trim().toLowerCase();
    if (!q) return stats.top_apps;
    return stats.top_apps.filter(
      (a) =>
        a.app_name.toLowerCase().includes(q) ||
        a.last_title.toLowerCase().includes(q)
    );
  }, [appSearch, stats.top_apps]);

  const filteredKeys = useMemo(() => {
    const q = keySearch.trim().toLowerCase();
    if (!q) return stats.top_keys;
    return stats.top_keys.filter((k) => k.key_name.toLowerCase().includes(q));
  }, [keySearch, stats.top_keys]);

  return (
    <div className="flex min-h-screen flex-col bg-neutral-50 text-neutral-900 dark:bg-neutral-950 dark:text-neutral-100">
      {/* Header */}
      <header className="sticky top-0 z-10 border-b border-neutral-200/80 bg-neutral-50/90 backdrop-blur dark:border-neutral-800/80 dark:bg-neutral-950/90">
        <div className="mx-auto flex h-14 max-w-6xl items-center justify-between gap-4 px-5">
          <div className="flex items-center gap-3">
            <div className="flex h-7 w-7 items-center justify-center rounded-md bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950">
              <Activity className="h-4 w-4" />
            </div>
            <div className="flex items-baseline gap-2.5">
              <span className="text-sm font-semibold tracking-tight">Nabız</span>
              <span className="flex items-center gap-1.5 text-[11px] text-neutral-500 dark:text-neutral-400">
                <span
                  className={`h-1.5 w-1.5 rounded-full ${
                    status.paused
                      ? "bg-amber-500"
                      : status.is_idle
                        ? "bg-neutral-400"
                        : "bg-emerald-500"
                  }`}
                />
                {status.paused
                  ? "Duraklatıldı"
                  : status.is_idle
                    ? "Boşta"
                    : status.current_app || "Aktif"}
              </span>
            </div>
          </div>

          <nav className="flex items-center gap-1 rounded-lg border border-neutral-200 bg-white p-0.5 dark:border-neutral-800 dark:bg-neutral-900">
            {TABS.map((t) => (
              <button
                key={t.id}
                onClick={() => setTab(t.id)}
                className={`flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors ${
                  tab === t.id
                    ? "bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950"
                    : "text-neutral-600 hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100"
                }`}
              >
                {t.icon}
                <span>{t.label}</span>
              </button>
            ))}
          </nav>

          <div className="flex items-center gap-1.5">
            <button
              onClick={togglePause}
              title={status.paused ? "Takibi devam ettir" : "Takibi duraklat"}
              className="flex h-8 w-8 items-center justify-center rounded-md border border-neutral-200 bg-white text-neutral-600 hover:text-neutral-900 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100"
            >
              {status.paused ? (
                <Play className="h-3.5 w-3.5" />
              ) : (
                <Pause className="h-3.5 w-3.5" />
              )}
            </button>
            <button
              onClick={() => setDark((d) => !d)}
              title="Tema değiştir"
              className="flex h-8 w-8 items-center justify-center rounded-md border border-neutral-200 bg-white text-neutral-600 hover:text-neutral-900 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100"
            >
              {dark ? <Sun className="h-3.5 w-3.5" /> : <Moon className="h-3.5 w-3.5" />}
            </button>
            <button
              onClick={() => setSettingsOpen(true)}
              title="Ayarlar ve Gizlilik"
              className="flex h-8 w-8 items-center justify-center rounded-md border border-neutral-200 bg-white text-neutral-600 hover:text-neutral-900 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100"
            >
              <Settings className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      </header>

      {/* Main Content */}
      <main className="mx-auto w-full max-w-6xl flex-1 px-5 py-6">
        {/* Range selector row */}
        <div className="mb-5 flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-base font-semibold tracking-tight">
              {tab === "overview" && "Kullanım Özeti"}
              {tab === "apps" && "Uygulama Süreleri"}
              {tab === "keyboard" && "Klavye İstatistikleri"}
              {tab === "network" && "İnternet Kullanımı"}
            </h1>
            <p className="mt-0.5 text-xs text-neutral-500 dark:text-neutral-400">
              {range === "today"
                ? "Bugünkü anlık veriler"
                : `${stats.start_date} — ${stats.end_date}`}
            </p>
          </div>

          <div className="flex items-center gap-2">
            <div className="flex items-center rounded-md border border-neutral-200 bg-white p-0.5 dark:border-neutral-800 dark:bg-neutral-900">
              {RANGES.map((r) => (
                <button
                  key={r.id}
                  onClick={() => setRange(r.id)}
                  className={`rounded px-2.5 py-1 text-xs font-medium transition-colors ${
                    range === r.id
                      ? "bg-neutral-100 text-neutral-900 dark:bg-neutral-800 dark:text-neutral-100"
                      : "text-neutral-500 hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100"
                  }`}
                >
                  {r.label}
                </button>
              ))}
            </div>
            <button
              onClick={fetchStats}
              title="Yenile"
              className="flex h-7 w-7 items-center justify-center rounded-md border border-neutral-200 bg-white text-neutral-500 hover:text-neutral-900 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100"
            >
              <RotateCcw className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        {/* OVERVIEW TAB */}
        {tab === "overview" && (
          <div className="space-y-5">
            {/* 4 KPI cards */}
            <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
              <KpiCard
                label="Aktif Süre"
                value={formatDuration(stats.active_seconds)}
                sub={`Boşta: ${formatDuration(stats.idle_seconds)}`}
                icon={<Activity className="h-3.5 w-3.5" />}
              />
              <KpiCard
                label="Toplam Tuş Basımı"
                value={formatNumber(stats.key_presses)}
                sub={
                  stats.top_keys[0]
                    ? `En çok: ${stats.top_keys[0].key_name} (${formatNumber(stats.top_keys[0].count)})`
                    : "Henüz kayıt yok"
                }
                icon={<Keyboard className="h-3.5 w-3.5" />}
              />
              <KpiCard
                label="İnternet Kullanımı"
                value={formatBytes(totalBytes)}
                sub={`↓ ${formatBytes(stats.bytes_rx)}  ↑ ${formatBytes(stats.bytes_tx)}`}
                icon={<Wifi className="h-3.5 w-3.5" />}
              />
              <KpiCard
                label="Fare Tıklaması"
                value={formatNumber(stats.mouse_clicks)}
                sub={`Kaydırma: ${formatNumber(stats.scroll_ticks)}`}
                icon={<MousePointerClick className="h-3.5 w-3.5" />}
              />
            </div>

            {/* Activity chart */}
            <section className="rounded-lg border border-neutral-200 bg-white p-5 dark:border-neutral-800 dark:bg-neutral-900/60">
              <div className="mb-4 flex items-center justify-between">
                <h2 className="text-xs font-semibold uppercase tracking-wider text-neutral-500 dark:text-neutral-400">
                  {range === "today" ? "Saatlik Aktif Süre" : "Günlük Aktif Süre"}
                </h2>
                <span className="text-[11px] text-neutral-400 tabular-nums">
                  Toplam {formatDuration(stats.active_seconds)}
                </span>
              </div>
              <MiniBarChart
                data={activityChartData}
                emptyText="Kullanım başladığında saatlik grafik burada görünecek"
              />
            </section>

            {/* Bottom 2 columns: Top Apps + Top Keys */}
            <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
              <section className="rounded-lg border border-neutral-200 bg-white p-5 dark:border-neutral-800 dark:bg-neutral-900/60">
                <div className="mb-4 flex items-center justify-between">
                  <h2 className="text-xs font-semibold uppercase tracking-wider text-neutral-500 dark:text-neutral-400">
                    En Çok Kullanılan Uygulamalar
                  </h2>
                  <button
                    onClick={() => setTab("apps")}
                    className="text-xs text-neutral-500 hover:text-neutral-900 dark:hover:text-neutral-100"
                  >
                    Tümü →
                  </button>
                </div>
                {stats.top_apps.length === 0 ? (
                  <p className="py-8 text-center text-xs text-neutral-400">
                    Henüz uygulama verisi yok
                  </p>
                ) : (
                  <div className="space-y-3">
                    {stats.top_apps.slice(0, 5).map((app) => (
                      <div key={app.app_name} className="space-y-1">
                        <div className="flex items-center justify-between text-xs">
                          <span className="truncate font-medium">
                            {app.app_name}
                          </span>
                          <span className="ml-2 shrink-0 text-neutral-500 tabular-nums dark:text-neutral-400">
                            {formatDuration(app.seconds)} · %{app.share.toFixed(0)}
                          </span>
                        </div>
                        <div className="h-1.5 w-full overflow-hidden rounded-full bg-neutral-100 dark:bg-neutral-800">
                          <div
                            className="h-full rounded-full bg-neutral-900 transition-all dark:bg-neutral-100"
                            style={{ width: `${Math.max(app.share, 1.5)}%` }}
                          />
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </section>

              <section className="rounded-lg border border-neutral-200 bg-white p-5 dark:border-neutral-800 dark:bg-neutral-900/60">
                <div className="mb-4 flex items-center justify-between">
                  <h2 className="text-xs font-semibold uppercase tracking-wider text-neutral-500 dark:text-neutral-400">
                    En Çok Basılan Tuşlar
                  </h2>
                  <button
                    onClick={() => setTab("keyboard")}
                    className="text-xs text-neutral-500 hover:text-neutral-900 dark:hover:text-neutral-100"
                  >
                    Klavye →
                  </button>
                </div>
                {stats.top_keys.length === 0 ? (
                  <p className="py-8 text-center text-xs text-neutral-400">
                    Henüz tuş verisi yok
                  </p>
                ) : (
                  <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                    {stats.top_keys.slice(0, 8).map((k) => (
                      <div
                        key={k.key_name}
                        className="flex flex-col items-center justify-center rounded-md border border-neutral-200 bg-neutral-50 px-2 py-2.5 dark:border-neutral-800 dark:bg-neutral-950/60"
                      >
                        <span className="font-mono text-xs font-semibold">
                          {k.key_name}
                        </span>
                        <span className="mt-1 text-[11px] text-neutral-500 tabular-nums dark:text-neutral-400">
                          {formatNumber(k.count)}
                        </span>
                      </div>
                    ))}
                  </div>
                )}
              </section>
            </div>

            {/* Mouse Buttons Breakdown */}
            <section className="rounded-lg border border-neutral-200 bg-white p-5 dark:border-neutral-800 dark:bg-neutral-900/60">
              <div className="mb-4 flex items-center justify-between">
                <h2 className="text-xs font-semibold uppercase tracking-wider text-neutral-500 dark:text-neutral-400">
                  Fare Tuşları
                </h2>
                <span className="text-[11px] text-neutral-400 tabular-nums">
                  Toplam {formatNumber(stats.mouse_clicks)} tıklama · {formatNumber(stats.scroll_ticks)} kaydırma
                </span>
              </div>
              {stats.mouse_buttons.length === 0 ? (
                <p className="py-4 text-center text-xs text-neutral-400">
                  Fare tıklamaları başladığında tuş dağılımı burada görünecek
                </p>
              ) : (
                <div className="grid grid-cols-2 gap-2 sm:grid-cols-5">
                  {stats.mouse_buttons.map((b) => (
                    <div
                      key={b.button_name}
                      className="flex flex-col items-center justify-center rounded-md border border-neutral-200 bg-neutral-50 px-3 py-2.5 dark:border-neutral-800 dark:bg-neutral-950/60"
                    >
                      <span className="text-xs font-medium">{b.button_name}</span>
                      <span className="mt-1 text-sm font-semibold tabular-nums">
                        {formatNumber(b.count)}
                      </span>
                      <span className="text-[10px] text-neutral-400 tabular-nums">
                        %{b.share.toFixed(1)}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </section>
          </div>
        )}

        {/* APPS TAB */}
        {tab === "apps" && (
          <section className="rounded-lg border border-neutral-200 bg-white dark:border-neutral-800 dark:bg-neutral-900/60">
            <div className="flex items-center justify-between gap-3 border-b border-neutral-200 px-4 py-3 dark:border-neutral-800">
              <div className="relative flex-1 max-w-xs">
                <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-neutral-400" />
                <input
                  value={appSearch}
                  onChange={(e) => setAppSearch(e.target.value)}
                  placeholder="Uygulama veya pencere ara..."
                  className="h-8 w-full rounded-md border border-neutral-200 bg-neutral-50 pl-8 pr-3 text-xs outline-none focus:border-neutral-400 dark:border-neutral-800 dark:bg-neutral-950 dark:focus:border-neutral-600"
                />
              </div>
              <span className="text-xs text-neutral-400 tabular-nums">
                {filteredApps.length} uygulama
              </span>
            </div>

            {filteredApps.length === 0 ? (
              <p className="py-12 text-center text-xs text-neutral-400">
                Kayıtlı uygulama bulunamadı
              </p>
            ) : (
              <div className="divide-y divide-neutral-100 dark:divide-neutral-800/70">
                {filteredApps.map((app) => (
                  <div
                    key={app.app_name}
                    className="flex items-center justify-between gap-4 px-4 py-3"
                  >
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2">
                        <span className="truncate text-sm font-medium">
                          {app.app_name}
                        </span>
                      </div>
                      {app.last_title && (
                        <p className="mt-0.5 truncate text-[11px] text-neutral-400">
                          {app.last_title}
                        </p>
                      )}
                    </div>
                    <div className="hidden w-28 sm:block">
                      <div className="h-1.5 w-full overflow-hidden rounded-full bg-neutral-100 dark:bg-neutral-800">
                        <div
                          className="h-full rounded-full bg-neutral-900 dark:bg-neutral-100"
                          style={{ width: `${Math.max(app.share, 1.5)}%` }}
                        />
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => toggleAppBg(app.app_name, app.track_bg)}
                      title={
                        app.track_bg
                          ? "Arka plan takibini kapat"
                          : "Bu uygulamayı arka planda da say"
                      }
                      className={`shrink-0 rounded-md border px-2 py-1 text-[10px] font-medium transition-colors ${
                        app.track_bg
                          ? "border-neutral-900 bg-neutral-900 text-white dark:border-neutral-100 dark:bg-neutral-100 dark:text-neutral-950"
                          : "border-neutral-200 bg-transparent text-neutral-400 hover:border-neutral-400 hover:text-neutral-700 dark:border-neutral-800 dark:hover:border-neutral-600 dark:hover:text-neutral-300"
                      }`}
                    >
                      {app.track_bg ? "Arka plan ✓" : "Arka plan"}
                    </button>
                    <div className="w-36 shrink-0 text-right tabular-nums">
                      <div className="text-xs font-medium">
                        {formatDuration(app.seconds)}
                        <span className="ml-1 text-[10px] font-normal text-neutral-400">
                          %{app.share.toFixed(1)}
                        </span>
                      </div>
                      {app.bg_seconds > 0 && (
                        <div className="text-[11px] text-neutral-400">
                          Arka plan: {formatDuration(app.bg_seconds)}
                        </div>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </section>
        )}

        {/* KEYBOARD TAB */}
        {tab === "keyboard" && (
          <div className="space-y-5">
            <section className="rounded-lg border border-neutral-200 bg-white p-5 dark:border-neutral-800 dark:bg-neutral-900/60">
              <div className="mb-4 flex items-center justify-between">
                <h2 className="text-xs font-semibold uppercase tracking-wider text-neutral-500 dark:text-neutral-400">
                  Klavye Isı Haritası
                </h2>
                <span className="text-xs text-neutral-400 tabular-nums">
                  Toplam {formatNumber(stats.key_presses)} tuş basımı
                </span>
              </div>
              <KeyboardHeatmap keys={stats.top_keys} />
            </section>

            <section className="rounded-lg border border-neutral-200 bg-white dark:border-neutral-800 dark:bg-neutral-900/60">
              <div className="flex items-center justify-between gap-3 border-b border-neutral-200 px-4 py-3 dark:border-neutral-800">
                <div className="relative flex-1 max-w-xs">
                  <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-neutral-400" />
                  <input
                    value={keySearch}
                    onChange={(e) => setKeySearch(e.target.value)}
                    placeholder="Tuş ara (örn. Space, Enter, A)..."
                    className="h-8 w-full rounded-md border border-neutral-200 bg-neutral-50 pl-8 pr-3 text-xs outline-none focus:border-neutral-400 dark:border-neutral-800 dark:bg-neutral-950 dark:focus:border-neutral-600"
                  />
                </div>
                <span className="text-xs text-neutral-400 tabular-nums">
                  {filteredKeys.length} farklı tuş
                </span>
              </div>

              {filteredKeys.length === 0 ? (
                <p className="py-10 text-center text-xs text-neutral-400">
                  Henüz tuş basımı kaydedilmedi
                </p>
              ) : (
                <div className="grid grid-cols-2 gap-px bg-neutral-100 sm:grid-cols-3 lg:grid-cols-4 dark:bg-neutral-800">
                  {filteredKeys.map((k) => (
                    <div
                      key={k.key_name}
                      className="flex items-center justify-between bg-white px-4 py-2.5 dark:bg-neutral-900"
                    >
                      <span className="font-mono text-xs font-semibold">
                        {k.key_name}
                      </span>
                      <span className="text-right text-xs text-neutral-500 tabular-nums dark:text-neutral-400">
                        {formatNumber(k.count)}
                        <span className="ml-1.5 text-[10px] text-neutral-400">
                          %{k.share.toFixed(1)}
                        </span>
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </section>
          </div>
        )}

        {/* NETWORK TAB */}
        {tab === "network" && (
          <div className="space-y-5">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <KpiCard
                label="Toplam Veri"
                value={formatBytes(totalBytes)}
                sub="İndirilen + Yüklenen"
                icon={<Wifi className="h-3.5 w-3.5" />}
              />
              <KpiCard
                label="İndirilen (Download)"
                value={formatBytes(stats.bytes_rx)}
                sub={`Anlık: ${formatSpeed(status.live_rx_bps)}`}
                icon={<ArrowDown className="h-3.5 w-3.5" />}
              />
              <KpiCard
                label="Yüklenen (Upload)"
                value={formatBytes(stats.bytes_tx)}
                sub={`Anlık: ${formatSpeed(status.live_tx_bps)}`}
                icon={<ArrowUp className="h-3.5 w-3.5" />}
              />
            </div>

            <section className="rounded-lg border border-neutral-200 bg-white p-5 dark:border-neutral-800 dark:bg-neutral-900/60">
              <div className="mb-4 flex items-center justify-between">
                <h2 className="text-xs font-semibold uppercase tracking-wider text-neutral-500 dark:text-neutral-400">
                  {range === "today"
                    ? "Saatlik Veri Kullanımı"
                    : "Günlük Veri Kullanımı"}
                </h2>
                <div className="flex items-center gap-3 text-[11px] text-neutral-500">
                  <span className="flex items-center gap-1">
                    <span className="h-2 w-2 rounded-[2px] bg-neutral-900 dark:bg-neutral-100" />
                    İndirme
                  </span>
                  <span className="flex items-center gap-1">
                    <span className="h-2 w-2 rounded-[2px] bg-neutral-300 dark:bg-neutral-700" />
                    Yükleme
                  </span>
                </div>
              </div>
              <MiniBarChart
                data={networkChartData}
                emptyText="Ağ trafiği kaydedildiğinde grafik burada görünecek"
              />
            </section>
          </div>
        )}
      </main>

      {/* Settings / Privacy Modal */}
      {settingsOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/30 p-4 backdrop-blur-[2px]"
          onClick={() => {
            setSettingsOpen(false);
            setConfirmClear(false);
          }}
        >
          <div
            className="w-full max-w-md rounded-xl border border-neutral-200 bg-white p-5 shadow-lg dark:border-neutral-800 dark:bg-neutral-900"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-semibold">Ayarlar ve Gizlilik</h2>
              <button
                onClick={() => {
                  setSettingsOpen(false);
                  setConfirmClear(false);
                }}
                className="text-neutral-400 hover:text-neutral-700 dark:hover:text-neutral-200"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="mt-4 space-y-4 text-xs text-neutral-600 dark:text-neutral-400">
              <div className="flex items-center justify-between rounded-lg border border-neutral-200 bg-neutral-50 p-3 dark:border-neutral-800 dark:bg-neutral-950/60">
                <div>
                  <p className="font-medium text-neutral-900 dark:text-neutral-100">
                    Windows Açılışında Başlat
                  </p>
                  <p className="mt-0.5 text-[11px] text-neutral-500">
                    PC açıldığında sistem tepsisinde sessizce çalışır
                  </p>
                </div>
                <button
                  type="button"
                  onClick={toggleAutostart}
                  className={`relative h-5 w-9 shrink-0 rounded-full transition-colors ${
                    autostart
                      ? "bg-neutral-900 dark:bg-neutral-100"
                      : "bg-neutral-300 dark:bg-neutral-700"
                  }`}
                >
                  <span
                    className={`absolute top-0.5 h-4 w-4 rounded-full bg-white transition-transform dark:bg-neutral-950 ${
                      autostart ? "left-[18px]" : "left-0.5"
                    }`}
                  />
                </button>
              </div>

              <div className="rounded-lg border border-neutral-200 bg-neutral-50 p-3 dark:border-neutral-800 dark:bg-neutral-950/60">
                <p className="font-medium text-neutral-900 dark:text-neutral-100">
                  %100 Yerel ve Güvenli
                </p>
                <p className="mt-1 leading-relaxed">
                  Yazdığınız metinler veya şifreler asla kaydedilmez; yalnızca
                  hangi tuşa kaç kez basıldığının toplam sayacı yerel SQLite
                  veritabanında tutulur.
                </p>
                {status.db_path && (
                  <p className="mt-2 truncate font-mono text-[10px] text-neutral-400">
                    {status.db_path}
                  </p>
                )}
              </div>

              <div className="flex items-center gap-2">
                <button
                  onClick={handleExport}
                  className="flex flex-1 items-center justify-center gap-1.5 rounded-md border border-neutral-200 bg-white px-3 py-2 text-xs font-medium text-neutral-800 hover:bg-neutral-50 dark:border-neutral-700 dark:bg-neutral-800 dark:text-neutral-100 dark:hover:bg-neutral-700"
                >
                  <Download className="h-3.5 w-3.5" />
                  JSON Dışa Aktar
                </button>
                {!confirmClear ? (
                  <button
                    onClick={() => setConfirmClear(true)}
                    className="flex flex-1 items-center justify-center gap-1.5 rounded-md border border-red-200 bg-red-50 px-3 py-2 text-xs font-medium text-red-700 hover:bg-red-100 dark:border-red-900/60 dark:bg-red-950/40 dark:text-red-400"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    Verileri Sıfırla
                  </button>
                ) : (
                  <button
                    onClick={handleClear}
                    className="flex flex-1 items-center justify-center gap-1.5 rounded-md bg-red-600 px-3 py-2 text-xs font-medium text-white hover:bg-red-700"
                  >
                    Emin misin? Sil
                  </button>
                )}
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Subtle toast */}
      {toast && (
        <div className="fixed bottom-5 right-5 z-50 rounded-md border border-neutral-200 bg-neutral-900 px-3.5 py-2 text-xs font-medium text-white shadow-md dark:border-neutral-700 dark:bg-neutral-100 dark:text-neutral-950">
          {toast}
        </div>
      )}
    </div>
  );
}

interface KpiCardProps {
  label: string;
  value: string;
  sub: string;
  icon: React.ReactNode;
}

const KpiCard: React.FC<KpiCardProps> = ({ label, value, sub, icon }) => (
  <div className="rounded-lg border border-neutral-200 bg-white p-4 dark:border-neutral-800 dark:bg-neutral-900/60">
    <div className="flex items-center justify-between text-neutral-500 dark:text-neutral-400">
      <span className="text-[11px] font-medium">{label}</span>
      {icon}
    </div>
    <div className="mt-2 text-xl font-semibold tracking-tight tabular-nums">
      {value}
    </div>
    <div className="mt-1 truncate text-[11px] text-neutral-400 tabular-nums">
      {sub}
    </div>
  </div>
);
