<script setup lang="ts">
import { onMounted, onUnmounted } from "vue";
import { useRouter } from "vue-router";
import AppShell from "@/layouts/AppShell.vue";
import { useAppStore } from "@/stores/app";
import { useRepositoriesStore } from "@/stores/repositories";
import { useSafetyStore } from "@/stores/safety";
import { useUpdaterStore } from "@/stores/updater";
import { subscribeTauriEvents } from "@/composables/useTauriEvents";

const router = useRouter();
const appStore = useAppStore();
const repoStore = useRepositoriesStore();
const safetyStore = useSafetyStore();
const updaterStore = useUpdaterStore();

let cleanupEvents: (() => void) | null = null;
let updateCheckTimer: number | null = null;

onMounted(async () => {
  await updaterStore.initVersion();
  await appStore.bootstrap();
  await Promise.all([
    repoStore.loadDashboard(),
    repoStore.loadRepositories(),
    repoStore.loadGroups(),
    repoStore.loadTags(),
    repoStore.loadPending(),
    safetyStore.loadOverview(),
  ]);
  cleanupEvents = await subscribeTauriEvents(router);
  updateCheckTimer = window.setTimeout(() => {
    void updaterStore.checkForUpdates({ silent: true });
  }, 5000);
});

onUnmounted(() => {
  if (updateCheckTimer !== null) {
    window.clearTimeout(updateCheckTimer);
    updateCheckTimer = null;
  }
  if (cleanupEvents) cleanupEvents();
});
</script>

<template>
  <AppShell />
</template>
