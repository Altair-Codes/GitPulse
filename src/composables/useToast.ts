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
  toasts.value.push({ id, title, description, tone });
  setTimeout(() => {
    toasts.value = toasts.value.filter((t) => t.id !== id);
  }, 3600);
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
