<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { Camera, ZoomIn } from "@lucide/vue";
import { useI18n } from "vue-i18n";
import type { Client, ClientDetails } from "@shared/types/ui";
import EmptyStateCat from "@shared/components/common/EmptyStateCat.vue";

const { t } = useI18n();

const props = defineProps<{
    client: Client;
    clientDetails: ClientDetails | null;
    isLoadingDetails: boolean;
    isAuthenticated: boolean;
    ratingAvg: number | null;
    ratingCount: number;
    activeTab: "info" | "screenshots";
    slideDirection: "left" | "right";
    myRating: number | null;
}>();

const emit = defineEmits([
    "change-tab",
    "update:my-rating",
    "update:rating-avg",
    "update:rating-count",
    "update:client-details",
    "screenshot-click",
    "show-user-profile",
    "open-source-link",
]);

const candidateUrls = ref<string[]>([]);
const loadedUrls = ref<string[]>([]);
const failedUrls = ref<Set<string>>(new Set());
const showPlaceholder = ref(false);
let placeholderTimer: number | null = null;

const stopPlaceholderTimer = () => {
    if (placeholderTimer !== null) {
        window.clearTimeout(placeholderTimer);
        placeholderTimer = null;
    }
};

const schedulePlaceholder = () => {
    stopPlaceholderTimer();
    placeholderTimer = window.setTimeout(() => {
        placeholderTimer = null;
        if (visibleUrls.value.length === 0) {
            showPlaceholder.value = true;
        }
    }, 350);
};

watch(
    () => props.clientDetails?.screenshot_urls,
    (urls) => {
        if (candidateUrls.value.length > 0) return;
        if (!urls || urls.length === 0) return;
        candidateUrls.value = [...urls];
        schedulePlaceholder();
    },
    { immediate: true }
);

onBeforeUnmount(stopPlaceholderTimer);

const visibleUrls = computed(() =>
    candidateUrls.value.filter((url) => loadedUrls.value.includes(url))
);

const pendingCount = computed(
    () =>
        candidateUrls.value.filter(
            (url) =>
                !loadedUrls.value.includes(url) && !failedUrls.value.has(url)
        ).length
);

const isLoadingScreenshots = computed(
    () =>
        visibleUrls.value.length === 0 &&
        pendingCount.value > 0 &&
        !showPlaceholder.value
);

const emitDetailsUpdate = () => {
    if (!props.clientDetails) return;
    emit("update:client-details", {
        ...props.clientDetails,
        screenshot_urls: visibleUrls.value,
    });
};

const handleImageLoad = (url: string) => {
    if (failedUrls.value.has(url)) {
        failedUrls.value = new Set(
            [...failedUrls.value].filter((item) => item !== url)
        );
    }
    if (!loadedUrls.value.includes(url)) {
        loadedUrls.value = [...loadedUrls.value, url];
    }
    emitDetailsUpdate();
};

const handleImageError = (url: string) => {
    loadedUrls.value = loadedUrls.value.filter((item) => item !== url);
    failedUrls.value = new Set(failedUrls.value).add(url);
    emitDetailsUpdate();
};

const handleScreenshotClick = (event: MouseEvent, url: string) => {
    const index = visibleUrls.value.indexOf(url);
    if (index === -1) return;
    emit("screenshot-click", event, index);
};
</script>

<template>
    <div class="client-details">
        <div class="space-y-4">
            <div v-if="isLoadingDetails" class="text-center py-4">
                <div class="loading loading-spinner loading-md"></div>
                <p class="text-sm text-base-content/60 mt-2">
                    {{ t("client.details.loading") }}
                </p>
            </div>

            <div v-else-if="clientDetails">
                <div role="tablist" class="tabs tabs-boxed mb-4 w-fit mx-auto">
                    <button
                        type="button"
                        role="tab"
                        class="tab tab-active"
                        aria-selected="true"
                    >
                        <Camera class="w-4 h-4 mr-2" />
                        {{ t("client.details.screenshots_tab") }}
                    </button>
                </div>

                <div v-if="isLoadingScreenshots" class="text-center py-6">
                    <div class="loading loading-spinner loading-md"></div>
                </div>

                <div
                    v-else-if="visibleUrls.length === 0"
                    class="text-center py-6 text-base-content/60 flex flex-col items-center"
                >
                    <EmptyStateCat
                        class="w-40 h-auto mb-2 text-base-content/60"
                        :label="t('client.details.no_screenshots')"
                    />
                    <p>{{ t("client.details.no_screenshots") }}</p>
                </div>

                <div
                    class="screenshots-section grid grid-cols-1 sm:grid-cols-2"
                    :class="visibleUrls.length > 0 ? 'gap-2' : 'gap-0'"
                >
                    <div
                        v-for="(screenshot, index) in candidateUrls"
                        v-show="!failedUrls.has(screenshot)"
                        :key="screenshot"
                        class="screenshot-container group"
                    >
                        <div
                            class="relative overflow-hidden rounded border border-base-content/10 cursor-pointer"
                            @click.stop="
                                handleScreenshotClick($event, screenshot)
                            "
                        >
                            <img
                                :src="screenshot"
                                :alt="`${client.name} screenshot ${index + 1}`"
                                class="w-full h-auto block transition-opacity duration-200 group-hover:brightness-110"
                                :class="
                                    loadedUrls.includes(screenshot)
                                        ? 'opacity-100'
                                        : 'opacity-0'
                                "
                                @load="handleImageLoad(screenshot)"
                                @error="handleImageError(screenshot)"
                            />
                            <div
                                class="absolute inset-0 bg-black/0 group-hover:bg-black/20 transition-colors duration-200 flex items-center justify-center pointer-events-none"
                            >
                                <ZoomIn
                                    class="w-6 h-6 text-white opacity-0 group-hover:opacity-100 transition-opacity duration-200"
                                />
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </div>
</template>

<style scoped>
.client-details {
    opacity: 0;
    max-height: 0;
    overflow: hidden;
    display: none;
    scrollbar-gutter: stable;
}

.screenshot-container {
    position: relative;
    overflow: hidden;
    border-radius: 0.2rem;
    transition: transform 0.2s ease;
}

.screenshot-container:hover {
    transform: translateY(-2px);
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.15);
}
</style>
