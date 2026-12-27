export type DateRange = "today" | "7d" | "30d" | "all";
export type TabId = "overview" | "apps" | "keyboard" | "network";

export interface AppStat {
  app_name: string;
  exe_path: string;
  last_title: string;
  seconds: number;
  bg_seconds: number;
  track_bg: boolean;
  share: number;
}

export interface KeyStat {
  key_name: string;
  count: number;
  share: number;
}

export interface MouseButtonStat {
  button_name: string;
  count: number;
  share: number;
}

export interface HourlyStat {
  hour: number;
  active_seconds: number;
  key_presses: number;
  mouse_clicks: number;
  bytes_rx: number;
  bytes_tx: number;
}

export interface DailyStat {
  date: string;
  active_seconds: number;
  idle_seconds: number;
  key_presses: number;
  mouse_clicks: number;
  bytes_rx: number;
  bytes_tx: number;
}

export interface DashboardStats {
  range: string;
  start_date: string;
  end_date: string;
  active_seconds: number;
  idle_seconds: number;
  key_presses: number;
  mouse_clicks: number;
  scroll_ticks: number;
  bytes_rx: number;
  bytes_tx: number;
  top_apps: AppStat[];
  top_keys: KeyStat[];
  mouse_buttons: MouseButtonStat[];
  hourly: HourlyStat[];
  daily: DailyStat[];
}

export interface TrackingStatus {
  paused: boolean;
  is_idle: boolean;
  current_app: string;
  current_title: string;
  live_rx_bps: number;
  live_tx_bps: number;
  db_path: string;
}
