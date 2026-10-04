<script setup lang="ts">
import { nextTick, ref } from 'vue';
import { defaults } from '../domain/types';
import { recordShortcut, shortcutLabel } from '../domain/shortcut';

const props = defineProps<{ modelValue: string; disabled?: boolean }>();
const emit = defineEmits<{ 'update:modelValue': [value: string]; recording: [value: boolean] }>();
const recording = ref(false); const message = ref('');
const manual = ref(false); const textInput = ref<HTMLInputElement>();
const mac = /Mac|iPhone|iPad/.test(navigator.platform);
let suppressedCode = '';
function stop() { recording.value = false; message.value = ''; emit('recording', false); }
function start() { manual.value = false; recording.value = true; message.value = ''; emit('recording', true); }
async function toggleManual() {
  stop(); manual.value = !manual.value;
  if (manual.value) { await nextTick(); textInput.value?.focus(); textInput.value?.select(); }
}
function textChanged(event: Event) { emit('update:modelValue', (event.target as HTMLInputElement).value); }
function textKeydown(event: KeyboardEvent) {
  if (event.key !== 'Tab' && event.key !== 'Escape') event.stopPropagation();
}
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
function reset() { stop(); manual.value = false; emit('update:modelValue', defaults.shortcut); }
</script>

<template>
  <div class="shortcut-editor">
    <div class="shortcut-controls">
      <button type="button" class="shortcut-record" :class="{ recording }" :disabled="disabled" :aria-pressed="recording" aria-label="Change global shortcut" aria-describedby="shortcut-help" @click="start" @keydown="keydown" @keyup="keyup" @blur="stop">{{ recording ? 'Press shortcut…' : shortcutLabel(props.modelValue, mac) }}</button>
      <button type="button" class="shortcut-type" :disabled="disabled" :aria-expanded="manual" aria-controls="shortcut-text" @click="toggleManual">{{ manual ? 'Hide text entry' : 'Type shortcut' }}</button>
      <button type="button" class="shortcut-reset" :disabled="disabled || recording || props.modelValue === defaults.shortcut" @click="reset">Reset default</button>
    </div>
    <input v-if="manual" id="shortcut-text" ref="textInput" class="shortcut-text" :value="props.modelValue" :disabled="disabled" aria-label="Global shortcut text" aria-describedby="shortcut-help" placeholder="Alt+Space" autocomplete="off" spellcheck="false" @input="textChanged" @keydown="textKeydown" />
    <p id="shortcut-help" aria-live="polite">{{ message || (recording ? 'Press your keys. Escape cancels.' : manual ? 'Type a combination, e.g. Alt+Space. Save preferences applies it.' : 'Click to record, or type a shortcut Windows intercepts.') }}</p>
  </div>
</template>

<style scoped>
.shortcut-editor{max-width:280px;min-width:205px}.shortcut-controls{display:flex;gap:7px;align-items:center;flex-wrap:wrap}.shortcut-record{background:var(--surface);border:1px solid var(--line);border-radius:6px;padding:10px 12px;min-width:170px;text-align:center;color:var(--code);font-size:15px}.shortcut-record.recording{border-color:var(--focus);color:var(--accent);background:var(--accent-soft)}.shortcut-type,.shortcut-reset{background:transparent;color:var(--accent);font-size:13px;padding:5px 0}.shortcut-text{width:100%;margin-top:8px;border:1px solid var(--line);border-radius:6px;background:var(--surface);color:var(--code);padding:9px 10px;font-size:15px}.shortcut-editor p{font-size:13px;color:var(--muted);line-height:1.6;margin:6px 0 0}@media(max-width:780px){.shortcut-editor{min-width:150px}.shortcut-record{min-width:150px}}
</style>
