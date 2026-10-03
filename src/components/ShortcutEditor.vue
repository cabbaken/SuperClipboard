<script setup lang="ts">
import { ref } from 'vue';
import { defaults } from '../domain/types';
import { recordShortcut, shortcutLabel } from '../domain/shortcut';

const props = defineProps<{ modelValue: string; disabled?: boolean }>();
const emit = defineEmits<{ 'update:modelValue': [value: string]; recording: [value: boolean] }>();
const recording = ref(false); const message = ref('');
const mac = /Mac|iPhone|iPad/.test(navigator.platform);
let suppressedCode = '';
function stop() { recording.value = false; message.value = ''; emit('recording', false); }
function start() { recording.value = true; message.value = ''; emit('recording', true); }
function keydown(event: KeyboardEvent) {
  if (suppressedCode && event.code === suppressedCode) { event.preventDefault(); event.stopPropagation(); return; }
  if (!recording.value) return;
  if (event.key === 'Tab') { stop(); return; }
  event.preventDefault(); event.stopPropagation();
  if (event.key === 'Escape') { suppressedCode = event.code; stop(); return; }
  const result = recordShortcut(event);
  message.value = result.error ?? '';
  if (result.shortcut) { suppressedCode = event.code; emit('update:modelValue', result.shortcut); stop(); }
}
function keyup(event: KeyboardEvent) {
  if (event.code === suppressedCode || recording.value) { event.preventDefault(); event.stopPropagation(); }
  if (event.code === suppressedCode) suppressedCode = '';
}
function reset() { stop(); emit('update:modelValue', defaults.shortcut); }
</script>

<template>
  <div class="shortcut-editor">
    <div class="shortcut-controls">
      <button type="button" class="shortcut-record" :class="{ recording }" :disabled="disabled" :aria-pressed="recording" aria-label="Change global shortcut" aria-describedby="shortcut-help" @click="start" @keydown="keydown" @keyup="keyup" @blur="stop">{{ recording ? 'Press shortcut…' : shortcutLabel(props.modelValue, mac) }}</button>
      <button type="button" class="shortcut-reset" :disabled="disabled || recording || props.modelValue === defaults.shortcut" @click="reset">Reset default</button>
    </div>
    <p id="shortcut-help" aria-live="polite">{{ message || (recording ? 'Press your keys. Escape cancels.' : 'Click the shortcut to change it.') }}</p>
  </div>
</template>

<style scoped>
.shortcut-editor{max-width:280px;min-width:205px}.shortcut-controls{display:flex;gap:7px;align-items:center;flex-wrap:wrap}.shortcut-record{background:var(--surface);border:1px solid var(--line);border-radius:6px;padding:10px 12px;min-width:170px;text-align:center;color:var(--code);font-size:14px}.shortcut-record.recording{border-color:var(--focus);color:var(--green);background:var(--green-soft)}.shortcut-reset{background:transparent;color:var(--green);font-size:12px;padding:5px 0}.shortcut-editor p{font-size:12px;color:var(--muted);line-height:1.6;margin:6px 0 0}@media(max-width:780px){.shortcut-editor{min-width:150px}.shortcut-record{min-width:150px}}
</style>
