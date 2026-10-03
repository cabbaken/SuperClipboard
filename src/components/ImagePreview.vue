<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from 'vue';
import { adapter } from '../adapters';
const props = defineProps<{ hash: string; thumbnail?: boolean }>();
const element = ref<HTMLElement>();
const visible = ref(!props.thumbnail);
const url = ref(''); const error = ref(''); let generation = 0;
let observer: IntersectionObserver | undefined;
function releaseUrl() { if (url.value) URL.revokeObjectURL(url.value); url.value = ''; }
watch([() => props.hash, visible], async ([hash, inView]) => {
  const current = ++generation; releaseUrl(); error.value = '';
  if (!inView) return;
  try {
    const bytes = await adapter.payload(hash);
    if (current === generation) url.value = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: 'image/png' }));
  } catch (e) { if (current === generation) error.value = String(e); }
}, { immediate: true });
function imageError() { releaseUrl(); error.value = 'Saved image could not be displayed.'; }
onMounted(() => {
  if (visible.value || !element.value) return;
  if (typeof IntersectionObserver === 'undefined') { visible.value = true; return; }
  observer = new IntersectionObserver(entries => {
    if (entries.some(entry => entry.isIntersecting)) { visible.value = true; observer?.disconnect(); }
  }, { rootMargin: '200px' });
  observer.observe(element.value);
});
onUnmounted(() => { generation++; observer?.disconnect(); releaseUrl(); });
</script>
<template>
  <div ref="element" class="image-preview" :class="{ 'image-thumbnail': thumbnail }"><img v-if="url" :src="url" :alt="thumbnail ? 'Clipboard image thumbnail' : 'Saved clipboard image'" :loading="thumbnail ? 'lazy' : 'eager'" @error="imageError" /><p v-else>{{ error || 'Loading saved image…' }}</p></div>
</template>
