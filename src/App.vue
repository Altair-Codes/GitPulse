<script setup lang="ts">
import { onMounted, onUnmounted } from "vue";
import { useRouter } from "vue-router";
import AppShell from "@/layouts/AppShell.vue";
import { useAppStore } from "@/stores/app";
import { useRepositoriesStore } from "@/stores/repositories";
import { subscribeTauriEvents } from "@/composables/useTauriEvents";

const router = useRouter();
const appStore = useAppStore();
const repoStore = useRepositoriesStore();

let cleanupEvents: (() => void) | null = null;

onMounted(async () => {
  await appStore.bootstrap();
  await Promise.all([
    repoStore.loadDashboard(),
    repoStore.loadRepositories(),
    repoStore.loadGroups(),
    repoStore.loadTags(),
    repoStore.loadPending(),
  ]);
  cleanupEvents = await subscribeTauriEvents(router);
});

onUnmounted(() => {
  if (cleanupEvents) cleanupEvents();
});
</script>

<template>
  <AppShell />
</template>
