export function formatDuration(totalSeconds: number): string {
  const s = Math.max(0, Math.floor(totalSeconds));
  const hours = Math.floor(s / 3600);
  const minutes = Math.floor((s % 3600) / 60);
  const seconds = s % 60;
  if (hours > 0) {
    return `${hours} sa ${minutes} dk`;
  }
  if (minutes > 0) {
    return `${minutes} dk`;
  }
  return `${seconds} sn`;
}

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "0 MB";
  const kb = 1024;
  const mb = kb * 1024;
  const gb = mb * 1024;
  if (bytes >= gb) {
    return `${(bytes / gb).toFixed(2)} GB`;
  }
  if (bytes >= mb) {
    return `${(bytes / mb).toFixed(1)} MB`;
  }
  if (bytes >= kb) {
    return `${(bytes / kb).toFixed(0)} KB`;
  }
  return `${bytes} B`;
}

export function formatSpeed(bps: number): string {
  if (!bps || bps <= 0) return "0 KB/s";
  const kb = 1024;
  const mb = kb * 1024;
  if (bps >= mb) {
    return `${(bps / mb).toFixed(1)} MB/s`;
  }
  return `${Math.max(1, Math.round(bps / kb))} KB/s`;
}

export function formatNumber(n: number): string {
  return new Intl.NumberFormat("tr-TR").format(Math.max(0, Math.round(n)));
}

export function shortDate(iso: string): string {
  const parts = iso.split("-");
  if (parts.length !== 3) return iso;
  return `${parts[2]}.${parts[1]}`;
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}
