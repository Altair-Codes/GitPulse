let initialized = false;

function resolveWheelDeltaY(e: WheelEvent, container: HTMLElement): number {
  if (e.deltaMode === 1) return e.deltaY * 20;
  if (e.deltaMode === 2) return e.deltaY * container.clientHeight;
  return e.deltaY;
}

/**
 * 严格隔离嵌套子容器（.gp-subscroll）的纵向滚轮事件，
 * 阻止 macOS WKWebView 在子列表滚到顶部/底部后产生滚动穿透牵动外部滚动条。
 */
export function initSubScrollIsolation(): void {
  if (initialized || typeof window === "undefined") return;
  initialized = true;

  window.addEventListener(
    "wheel",
    (e: WheelEvent) => {
      if (e.defaultPrevented || e.ctrlKey) return;
      if (e.deltaY === 0 || Math.abs(e.deltaY) < Math.abs(e.deltaX)) return;

      const target = e.target instanceof Element ? e.target : null;
      if (!target) return;

      let sub = target.closest<HTMLElement>(".gp-subscroll");
      while (sub && sub.scrollHeight <= sub.clientHeight + 1) {
        sub = sub.parentElement?.closest<HTMLElement>(".gp-subscroll") ?? null;
      }
      if (!sub) return;

      const deltaPx = resolveWheelDeltaY(e, sub);
      const maxScrollTop = Math.max(0, sub.scrollHeight - sub.clientHeight);

      if (deltaPx < 0 && sub.scrollTop + deltaPx <= 0) {
        sub.scrollTop = 0;
        if (e.cancelable) e.preventDefault();
      } else if (deltaPx > 0 && sub.scrollTop + deltaPx >= maxScrollTop) {
        sub.scrollTop = maxScrollTop;
        if (e.cancelable) e.preventDefault();
      }
    },
    { passive: false, capture: true }
  );
}
