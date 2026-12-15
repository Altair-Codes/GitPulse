import { ref } from "vue";

export interface ToastMessage {
  id: number;
  title: string;
  description?: string;
  tone: "info" | "success" | "warning" | "error";
}

const toasts = ref<ToastMessage[]>([]);
let seq = 1;

export function pushToast(
  title: string,
  tone: ToastMessage["tone"] = "info",
  description?: string
) {
  const id = seq++;
  const durationMs = tone === "error" ? 7000 : tone === "warning" ? 5000 : 3600;
  toasts.value.push({ id, title, description, tone });
  setTimeout(() => {
    toasts.value = toasts.value.filter((t) => t.id !== id);
  }, durationMs);
}

export function dismissToast(id: number) {
  toasts.value = toasts.value.filter((t) => t.id !== id);
}

export function useToast() {
  return {
    toasts,
    pushToast,
    dismissToast,
  };
}
