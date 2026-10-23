<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';

defineProps<{ disabled: boolean }>();
const emit = defineEmits<{ change: [enabled: boolean | undefined]; loading: [value: boolean] }>();
const enabled = ref(false); const loading = ref(true); const error = ref('');
let disposed = false;
async function load() {
  loading.value = true; error.value = ''; emit('loading', true); emit('change', undefined);
  try {
    const value = await invoke<boolean>('startup_enabled');
    if (disposed) return;
    enabled.value = value; emit('change', value);
  } catch (cause) {
    if (!disposed) error.value = `Could not read the sign-in startup setting: ${String(cause)}`;
  } finally {
    if (!disposed) { loading.value = false; emit('loading', false); }
  }
}
onMounted(load);
onUnmounted(() => { disposed = true; emit('loading', false); });
</script>

<template>
  <div class="settings-row startup-row">
    <div>
      <strong id="startup-label">Start SuperClipboard when I sign in</strong>
      <p id="startup-help">Starts in the tray. Save preferences to apply. Portable builds use this copy's current location.</p>
      <p v-if="loading" role="status">Checking system startup settings…</p>
      <div v-if="error" class="startup-error" role="alert">{{ error }} You can still save other preferences.
        <button class="secondary-button" :disabled="disabled" @click="load">Retry startup check</button>
      </div>
    </div>
    <input v-model="enabled" class="startup-checkbox" type="checkbox" aria-labelledby="startup-label" aria-describedby="startup-help" :disabled="disabled || loading || !!error" @change="emit('change', enabled)" />
  </div>
</template>

<style scoped>
.startup-checkbox{width:20px;height:20px;flex:none;accent-color:var(--accent);cursor:pointer}
.startup-checkbox:disabled{cursor:default}
.startup-row p{max-width:350px}
.startup-error{font-size:13px;line-height:1.6;color:var(--error);max-width:350px;overflow-wrap:anywhere;margin-top:8px}
.startup-error button{display:block;margin-top:8px}
</style>
