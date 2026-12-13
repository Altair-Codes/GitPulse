import { ref } from "vue";

const isOpen = ref(false);

export function openCommandPalette() {
  isOpen.value = true;
}

export function closeCommandPalette() {
  isOpen.value = false;
}

export function toggleCommandPalette() {
  isOpen.value = !isOpen.value;
}

export function useCommandPalette() {
  return {
    isOpen,
    openCommandPalette,
    closeCommandPalette,
    toggleCommandPalette,
  };
}
