<script setup lang="ts">
import { computed } from 'vue';
import { LoaderCircle, X } from 'lucide-vue-next';
import { formatBytes } from '../domain/format';
import type { TransferProgress } from '../adapters/transfers';
const props = defineProps<{ progress: TransferProgress }>();
defineEmits<{ cancel: [] }>();
const label = computed(() => ({ checking: 'Checking source', verifying: 'Verifying cached files', downloading: 'Transferring files', saving: 'Saving downloaded files', publishing: 'Copying local files', complete: 'Files ready', failed: 'Transfer stopped' }[props.progress.phase] ?? 'Transferring files'));
const canCancel = computed(() => !['publishing', 'complete', 'failed'].includes(props.progress.phase));
</script>
<template>
  <div class="file-transfer" role="status" aria-live="polite">
    <LoaderCircle class="transfer-spinner" :size="17" />
    <div class="transfer-description"><strong>{{ label }}</strong><small v-if="progress.total">{{ formatBytes(progress.received) }} / {{ formatBytes(progress.total) }}<span v-if="progress.name"> · {{ progress.name }}</span></small><small v-else>Files become available after verification.</small><progress v-if="progress.total" :value="progress.received" :max="progress.total" aria-label="File transfer progress" /></div>
    <button class="secondary-button" @click="$emit('cancel')" :disabled="!canCancel" aria-label="Cancel file transfer"><X :size="14" />Cancel</button>
  </div>
</template>
<style scoped>
.file-transfer { display: flex; align-items: center; gap: 10px; padding: 12px 16px; border-top: 1px solid var(--line); background: var(--surface); color: var(--text); }
.transfer-description { flex: 1; min-width: 0; display: grid; gap: 5px; font-size: 13px; }
.transfer-description small { color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
progress { width: 100%; height: 5px; accent-color: var(--accent); }
.file-transfer button { padding: 6px 8px; font-size: 12px; }
.transfer-spinner { flex-shrink: 0; animation: transfer-spin 1.2s linear infinite; }
@keyframes transfer-spin { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .transfer-spinner { animation: none; } }
</style>
