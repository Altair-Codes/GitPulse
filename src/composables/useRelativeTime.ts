export function formatRelativeTime(iso: string | null | undefined): string {
  if (!iso) return "暂无记录";
  const ts = Date.parse(iso);
  if (Number.isNaN(ts)) return iso;

  const diffMs = Date.now() - ts;
  const diffSec = Math.floor(diffMs / 1000);
  if (diffSec < 45) return "刚刚";
  const diffMin = Math.floor(diffSec / 60);
  if (diffMin < 60) return `${diffMin} 分钟前`;
  const diffHr = Math.floor(diffMin / 60);
  if (diffHr < 24) return `${diffHr} 小时前`;
  const diffDay = Math.floor(diffHr / 24);
  if (diffDay < 7) return `${diffDay} 天前`;

  // Switch to absolute date after 7 days
  const d = new Date(ts);
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  return `${y}-${m}-${day} ${hh}:${mm}`;
}

export function formatClockTime(iso: string): string {
  const ts = Date.parse(iso);
  if (Number.isNaN(ts)) return "";
  const d = new Date(ts);
  return d.toLocaleTimeString("zh-CN", {
    hour12: false,
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

export function getTimelineDayGroup(iso: string): string {
  const ts = Date.parse(iso);
  if (Number.isNaN(ts)) return "更早";
  const d = new Date(ts);
  const now = new Date();
  const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const startOfTarget = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const diffDays = Math.round((startOfToday - startOfTarget) / 86_400_000);

  const monthDay = `${d.getMonth() + 1}月${d.getDate()}日`;
  if (diffDays === 0) return `今天 · ${monthDay}`;
  if (diffDays === 1) return `昨天 · ${monthDay}`;
  if (diffDays > 1 && diffDays < 7) return `本周 · ${monthDay}`;
  return `${d.getFullYear()}年${monthDay}`;
}
