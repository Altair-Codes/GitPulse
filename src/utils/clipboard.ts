/**
 * Copy plain text to the system clipboard, falling back to a temporary
 * textarea + execCommand when navigator.clipboard is unavailable or blocked.
 */
export async function copyTextToClipboard(text: string): Promise<void> {
  if (!text) return;

  if (typeof navigator !== "undefined" && navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return;
    } catch {
      // Fallback below for WebView / non-secure contexts
    }
  }

  if (typeof document !== "undefined" && document.body) {
    const textarea = document.createElement("textarea");
    textarea.value = text;
    textarea.setAttribute("readonly", "");
    textarea.style.position = "fixed";
    textarea.style.top = "-9999px";
    textarea.style.left = "-9999px";
    textarea.style.opacity = "0";
    document.body.appendChild(textarea);

    const selection = document.getSelection();
    const prevRange =
      selection && selection.rangeCount > 0 ? selection.getRangeAt(0) : null;

    textarea.focus();
    textarea.select();
    textarea.setSelectionRange(0, text.length);

    try {
      const ok = document.execCommand("copy");
      if (ok) return;
    } finally {
      document.body.removeChild(textarea);
      if (selection) {
        selection.removeAllRanges();
        if (prevRange) selection.addRange(prevRange);
      }
    }
  }

  throw new Error("当前环境不支持剪贴板写入，请检查浏览器或系统剪贴板权限");
}
