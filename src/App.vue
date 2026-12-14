<script setup lang="ts">
import { onMounted, onUnmounted } from "vue";
import { useRouter } from "vue-router";
import AppShell from "@/layouts/AppShell.vue";
import { useAppStore } from "@/stores/app";
import { useRepositoriesStore } from "@/stores/repositories";
import { useSafetyStore } from "@/stores/safety";
import { subscribeTauriEvents } from "@/composables/useTauriEvents";

const router = useRouter();
const appStore = useAppStore();
const repoStore = useRepositoriesStore();
const safetyStore = useSafetyStore();

let cleanupEvents: (() => void) | null = null;

onMounted(async () => {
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
});

onUnmounted(() => {
  if (cleanupEvents) cleanupEvents();
});
</script>

<template>
  <AppShell />
</template>
