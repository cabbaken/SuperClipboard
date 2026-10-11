<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import { listen } from '@tauri-apps/api/event';
import { lan } from '../adapters/lan';
import type { LanConfig, LanStatus } from '../domain/lan';
const props = defineProps<{ desktop: boolean }>();
const status = ref<LanStatus>(); const config = ref<LanConfig>({ enabled: false, name: '', port: 45877, syncOnStartup: true });
const busy = ref(false); const error = ref(''); const message = ref(''); const invitation = ref(''); const incoming = ref(''); const override = ref(''); const endpoint = ref(''); const waiting = ref(false);
const addresses = ref<Record<string, string>>({}); const discovered = ref<{ id: string; name: string; address: string }[]>([]);
let dispose: (() => void) | undefined;
async function refresh() { const value = await lan.status(); if (!value) return; status.value = value; endpoint.value ||= value.addresses.find(a => !a.startsWith('127.')) || value.addresses[0] || ''; for (const peer of value.peers) addresses.value[peer.id] ??= peer.address; }
async function action(task: () => Promise<void>) { if (busy.value) return; busy.value = true; error.value = ''; message.value = ''; try { await task(); await refresh(); } catch (e) { error.value = String(e); } finally { busy.value = false; } }
async function save() { await action(async () => { await lan.configure({ ...config.value }); invitation.value = ''; message.value = config.value.enabled ? 'LAN sharing enabled' : 'LAN sharing disabled'; }); }
async function pair() { await action(async () => { const result = await lan.pair(incoming.value, override.value); waiting.value = !result.paired; message.value = result.paired ? `Paired with ${result.name}` : `Approve this device on ${result.name}, then choose Finish pairing.`; if (result.paired) incoming.value = ''; }); }
onMounted(async () => { if (!props.desktop) return; try { await refresh(); if (status.value) config.value = { ...status.value.config }; dispose = await listen('lan-changed', () => { void refresh().catch(e => { error.value = String(e); }); }); } catch (e) { error.value = String(e); } });
onUnmounted(() => dispose?.());
</script>

<template>
  <div class="lan-content">
    <p v-if="!desktop" class="modal-description">LAN sharing is available in the desktop app. This browser keeps history in local browser storage.</p>
    <template v-else>
      <p class="modal-description">Share history with approved computers on your LAN. Text and images stay available offline after sync. Your current clipboard stays as it is.</p>
      <div class="lan-config">
        <label><input v-model="config.enabled" type="checkbox" :disabled="busy" />Enable LAN sharing</label>
        <label>Device name<input v-model="config.name" aria-label="Device name" maxlength="128" :disabled="busy" /></label>
        <label>LAN port<input v-model.number="config.port" aria-label="LAN port" type="number" min="1" max="65535" :disabled="busy" /></label>
        <label><input v-model="config.syncOnStartup" type="checkbox" :disabled="busy" />Sync with paired devices on startup</label>
        <button class="primary-button" @click="save" :disabled="busy || !status">Save LAN settings</button>
      </div>
      <p v-if="status?.message" class="lan-error" role="alert">{{ status.message }}</p>
      <template v-if="status?.config.enabled && status.running">
        <h3>Pair a computer</h3>
        <p>On this computer, create a code and share it with the other computer. Codes expire after five minutes and approve one device.</p>
        <label>This computer's address<input v-model="endpoint" aria-label="This computer's address" placeholder="192.168.1.20:45877" :disabled="busy" /></label>
        <small>Use a reachable LAN or Tailscale IPv4 address and port. For Tailscale, enter this computer's 100.x address.</small>
        <button class="secondary-button" @click="action(async () => { invitation = await lan.invite(endpoint); })" :disabled="busy">Create pairing code</button>
        <label v-if="invitation">Pairing code<textarea :value="invitation" aria-label="Pairing code" readonly @focus="($event.target as HTMLTextAreaElement).select()"></textarea></label>
        <label>Code from the other computer<textarea v-model="incoming" aria-label="Code from the other computer" placeholder="Paste a pairing code…" :disabled="busy"></textarea></label>
        <label>Address override (optional)<input v-model="override" aria-label="Address override" placeholder="Use the code's address" :disabled="busy" /></label>
        <button class="primary-button" @click="pair" :disabled="busy || !incoming.trim()">{{ waiting ? 'Finish pairing' : 'Connect with code' }}</button>
        <div v-for="request in status.pending" :key="request.id" class="lan-peer">
          <strong>{{ request.name }} wants to pair</strong><p>{{ request.address }}</p>
          <small>Device key: {{ request.publicKey.slice(0, 16) }}</small>
          <p>Approve only the computer you shared the code with.</p>
          <div class="button-group"><button class="primary-button" @click="action(() => lan.approve(request.id, request.publicKey))" :disabled="busy">Approve {{ request.name }}</button><button class="secondary-button" @click="action(() => lan.reject(request.id))" :disabled="busy">Reject</button></div>
        </div>
        <h3>Paired computers</h3>
        <p v-if="!status.peers.length">No paired computers yet.</p>
        <div v-for="peer in status.peers" :key="peer.id" class="lan-peer">
          <strong>{{ peer.name }}</strong><p>{{ peer.lastSync ? `Last sync: ${new Date(peer.lastSync).toLocaleString()}` : 'Ready for first sync' }}</p>
          <label>Device address<input v-model="addresses[peer.id]" :aria-label="`Address for ${peer.name}`" :disabled="busy" /></label>
          <div class="button-group"><button class="secondary-button" @click="action(() => lan.address(peer.id, addresses[peer.id]!))" :disabled="busy">Update address</button><button class="primary-button" @click="action(async () => { const result = await lan.sync(peer.id); message = `${result.received} received · ${result.sent} sent`; })" :disabled="busy">Sync now with {{ peer.name }}</button><button class="secondary-button danger-text" @click="action(() => lan.forget(peer.id))" :disabled="busy">Remove {{ peer.name }}</button></div>
          <p v-if="peer.error" class="lan-error">{{ peer.error }}</p>
        </div>
        <button class="secondary-button" @click="action(async () => { discovered = await lan.discover(); message = discovered.length ? 'Nearby computers found' : 'No computers found. Use a pairing code and enter an address if discovery is blocked.'; })" :disabled="busy">Find nearby computers</button>
        <p v-for="peer in discovered" :key="peer.id">{{ peer.name }} · {{ peer.address }} · pairing code required</p>
        <p class="lan-note">Allow SuperClipboard through the firewall on your private network. Connections are encrypted and verified with paired device keys. Local-only clips stay excluded. Sync runs when requested or on startup; new copies need another sync.</p>
      </template>
      <p v-if="busy" role="status">Working…</p><p v-if="message" role="status">{{ message }}</p><p v-if="error" class="lan-error" role="alert">{{ error }}</p>
    </template>
  </div>
</template>

<style scoped>
.lan-content{overflow:auto;padding:0 0 8px;max-height:65vh;font-size:14px;line-height:1.5}.lan-content>p{color:var(--muted)}.lan-content label{display:flex;flex-direction:column;gap:6px;margin:12px 0;font-weight:500}.lan-config>label:has(input[type=checkbox]){flex-direction:row;align-items:center}.lan-content input:not([type=checkbox]),.lan-content textarea{background:var(--surface);color:var(--text);border:1px solid var(--line);border-radius:7px;padding:9px;width:100%;font:inherit}.lan-content textarea{min-height:72px;resize:vertical;overflow-wrap:anywhere}.lan-content small{display:block;color:var(--muted);margin:6px 0}.lan-peer{border:1px solid var(--line);border-radius:9px;padding:14px;margin:12px 0}.lan-peer .button-group{flex-wrap:wrap;gap:8px}.lan-error{color:var(--error)!important;overflow-wrap:anywhere}.lan-note{margin-top:20px}
</style>
