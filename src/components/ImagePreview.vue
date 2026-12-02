<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from 'vue';
import { adapter } from '../adapters';
const THUMBNAIL_MAX_WIDTH = 480;
const THUMBNAIL_MAX_HEIGHT = 280;
const DETAIL_MAX_WIDTH = 1600;
const DETAIL_MAX_HEIGHT = 1200;
const props = defineProps<{ hash: string; thumbnail?: boolean }>();
const element = ref<HTMLElement>();
const visible = ref(!props.thumbnail);
const url = ref(''); const error = ref(''); let generation = 0;
let observer: IntersectionObserver | undefined;
function releaseUrl() { if (url.value) URL.revokeObjectURL(url.value); url.value = ''; }
function toBlobPart(bytes: Uint8Array): BlobPart {
  if (bytes.buffer instanceof ArrayBuffer && bytes.byteOffset === 0 && bytes.byteLength === bytes.buffer.byteLength) return bytes.buffer;
  return new Uint8Array(bytes);
}
watch([() => props.hash, visible, () => props.thumbnail], async ([hash, inView, thumbnail]) => {
  const current = ++generation; releaseUrl(); error.value = '';
  if (!inView) return;
  try {
    const bytes = adapter.imagePreview
      ? await adapter.imagePreview(hash, thumbnail ? THUMBNAIL_MAX_WIDTH : DETAIL_MAX_WIDTH, thumbnail ? THUMBNAIL_MAX_HEIGHT : DETAIL_MAX_HEIGHT)
      : await adapter.payload(hash);
    if (current === generation) url.value = URL.createObjectURL(new Blob([toBlobPart(bytes)], { type: 'image/png' }));
  } catch (e) { if (current === generation) error.value = String(e); }
}, { immediate: true });
function imageError() { releaseUrl(); error.value = 'Saved image could not be displayed.'; }
onMounted(() => {
  if (!props.thumbnail || !element.value) return;
  if (typeof IntersectionObserver === 'undefined') { visible.value = true; return; }
  observer = new IntersectionObserver(entries => {
    const latest = entries[entries.length - 1];
    if (latest) visible.value = latest.isIntersecting;
  }, { rootMargin: '200px' });
  observer.observe(element.value);
});
onUnmounted(() => { generation++; observer?.disconnect(); releaseUrl(); });
</script>
<template>
  <div ref="element" class="image-preview" :class="{ 'image-thumbnail': thumbnail }"><img v-if="url" :src="url" :alt="thumbnail ? 'Clipboard image thumbnail' : 'Saved clipboard image'" :loading="thumbnail ? 'lazy' : 'eager'" decoding="async" @error="imageError" /><p v-else>{{ error || 'Loading saved image…' }}</p></div>
</template>
