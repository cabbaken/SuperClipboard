<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue';
import { listen } from '@tauri-apps/api/event';
import { Monitor, ShieldCheck, Plus, ArrowRight, RefreshCw } from 'lucide-vue-next';
import { lan } from '../adapters/lan';
import type { LanConfig, LanStatus } from '../domain/lan';
import DeviceRecovery from './DeviceRecovery.vue';
const props = defineProps<{ desktop: boolean }>();
const status = ref<LanStatus>();
const config = ref<LanConfig>({ enabled: false, name: '', port: 45877, syncOnStartup: true });
const busy = ref(false); const error = ref(''); const message = ref('');
const invitation = ref(''); const incoming = ref(''); const override = ref(''); const endpoint = ref('');
const waiting = ref(false); const pairingMode = ref<'invite' | 'join'>('invite');
const addresses = ref<Record<string, string>>({}); const discovered = ref<{ id: string; name: string; address: string }[]>([]);
const sharing = computed(() => status.value?.config.enabled);
let dispose: (() => void) | undefined; let disposed = false;
async function refresh() {
  const value = await lan.status(); if (!value || disposed) return;
  const previous = status.value;
  if (previous && previous.config.port !== value.config.port && endpoint.value.endsWith(`:${previous.config.port}`)) endpoint.value = `${endpoint.value.slice(0, endpoint.value.lastIndexOf(':'))}:${value.config.port}`;
  endpoint.value ||= value.addresses.find(a => !a.startsWith('127.')) || value.addresses[0] || '';
  for (const peer of value.peers) {
    if (addresses.value[peer.id] == null || addresses.value[peer.id] === previous?.peers.find(p => p.id === peer.id)?.address) addresses.value[peer.id] = peer.address;
  }
  status.value = value;
}
async function action(task: () => Promise<void>) {
  if (busy.value) return; busy.value = true; error.value = ''; message.value = '';
  try { await task(); await refresh(); } catch (e) { error.value = String(e); } finally { busy.value = false; }
}
async function save() {
  await action(async () => { await lan.configure({ ...config.value }); invitation.value = ''; message.value = config.value.enabled ? 'LAN sharing enabled' : 'LAN sharing disabled'; });
}
async function pair() {
  await action(async () => {
    const result = await lan.pair(incoming.value, override.value); waiting.value = !result.paired;
    message.value = result.paired ? `Paired with ${result.name}` : `Approve this device on ${result.name}, then choose Finish pairing.`;
    if (result.paired) incoming.value = '';
  });
}
async function load() { await refresh(); if (status.value) config.value = { ...status.value.config }; }
function tabKey(event: KeyboardEvent) {
  if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return;
  event.preventDefault(); pairingMode.value = event.key === 'Home' ? 'invite' : event.key === 'End' ? 'join' : pairingMode.value === 'invite' ? 'join' : 'invite';
  void nextTick(() => document.getElementById(`lan-${pairingMode.value}-tab`)?.focus());
}
onMounted(async () => {
  if (!props.desktop) return;
  try { await load(); } catch (e) { error.value = String(e); }
  if (disposed) return;
  try {
    const stop = await listen('lan-changed', () => { void refresh().catch(e => { error.value = String(e); }); });
    if (disposed) stop(); else dispose = stop;
  } catch (e) { error.value = String(e); }
});
onUnmounted(() => { disposed = true; dispose?.(); });
</script>

<template>
  <div class="lan-content">
    <p v-if="!desktop" class="lan-browser-note">LAN sharing is available in the desktop app. This browser keeps history in local browser storage.</p>
    <template v-else>
      <p class="lan-intro">New copies sync automatically to approved computers. Files transfer when you choose Copy or Download. Sync keeps your current clipboard unchanged.</p>
      <div class="lan-feedback" v-if="busy || message || error">
        <p v-if="busy" role="status">Working…</p><p v-else-if="message" role="status">{{ message }}</p>
        <p v-if="error" class="lan-error" role="alert">{{ error }}</p>
      </div>
      <div v-if="!status" class="lan-card"><p v-if="!error">Loading device settings…</p><button v-else class="secondary-button" @click="action(load)" :disabled="busy">Try again</button></div>
      <template v-else>
        <section v-if="sharing && status.pending.length" class="lan-card lan-requests" aria-label="Pairing requests">
          <h2><ShieldCheck :size="19" />Approve a computer</h2><p>Approval joins the requesting computer's shared group, including computers its members introduce. Check its name and device key before approving.</p>
          <article v-for="request in status.pending" :key="request.id" class="lan-request">
            <strong>{{ request.name }}</strong><small>{{ request.address }}</small><code class="lan-key">{{ request.publicKey }}</code>
            <div class="button-group"><button class="primary-button" @click="action(() => lan.approve(request.id, request.publicKey))" :disabled="busy">Approve {{ request.name }}</button><button class="secondary-button" @click="action(() => lan.reject(request.id))" :disabled="busy">Reject</button></div>
            <small>After approval, choose Finish pairing on the other computer.</small>
          </article>
        </section>
        <div class="lan-layout">
          <div class="lan-column">
            <section class="lan-card" aria-label="This computer">
              <div class="lan-card-heading"><h2><Monitor :size="19" />This computer</h2><span class="lan-state" :class="{ enabled: sharing && status.running }">{{ sharing ? status.running ? 'Sharing on' : 'Unavailable' : 'Sharing off' }}</span></div>
              <label>Device name<input v-model="config.name" aria-label="Device name" maxlength="128" :disabled="busy" /></label>
              <label class="lan-check"><input v-model="config.enabled" type="checkbox" aria-label="Enable LAN sharing" aria-describedby="lan-enable-help" :disabled="busy" /><span>Enable LAN sharing<small id="lan-enable-help">Enable on both computers, then save.</small></span></label>
              <details class="lan-details"><summary>Network settings</summary>
                <label>LAN port<input v-model.number="config.port" aria-label="LAN port" type="number" min="1" max="65535" :disabled="busy" /></label>
                <small>TCP port · default 45877. Allow it through the firewall. Nearby discovery uses UDP 45878.</small>
                <label class="lan-check"><input v-model="config.syncOnStartup" type="checkbox" :disabled="busy" /><span>Sync existing history on startup<small>New copies sync automatically while sharing is on.</small></span></label>
              </details>
              <button class="primary-button" @click="save" :disabled="busy">Save LAN settings</button>
              <DeviceRecovery :status="status" @refresh="refresh().catch(e => { error = String(e); })" />
            </section>
            <section class="lan-card" aria-label="Paired computers">
              <h2><Monitor :size="19" />Paired computers<span class="lan-count">{{ status.peers.length }}</span></h2>
              <p>Pairing joins a shared group. Approved members add their paired computers automatically. Group discovery needs v0.1.11 or newer on every computer.</p>
              <p v-if="!status.peers.length" class="lan-empty">No paired computers yet.<small>Add a computer using a pairing code.</small></p>
              <p v-else-if="!sharing">Enable and save LAN sharing to sync with these computers.</p>
              <article v-for="peer in status.peers" :key="peer.id" class="lan-peer">
                <strong>{{ peer.name }}</strong><small v-if="peer.introducedBy">Added through {{ status.peers.find(member => member.id === peer.introducedBy)?.name || 'another computer' }}</small><small>{{ peer.lastSync ? `Last sync: ${new Date(peer.lastSync).toLocaleString()}` : 'Ready for first sync' }}</small>
                <code>{{ peer.address }}</code>
                <button class="primary-button lan-sync" @click="action(async () => { const result = await lan.sync(peer.id); message = `${result.received} received · ${result.sent} sent`; })" :disabled="busy || !sharing"><RefreshCw :size="15" />Sync now with {{ peer.name }}</button>
                <details class="lan-details"><summary>Connection details</summary>
                  <label>Device address<input v-model="addresses[peer.id]" :aria-label="`Address for ${peer.name}`" :disabled="busy" /></label>
                  <small>Enter the other computer's reachable IPv4 address and port. For Tailscale, use its 100.x address.</small>
                  <button class="secondary-button" @click="action(() => lan.address(peer.id, addresses[peer.id]!))" :disabled="busy">Update address</button>
                </details>
                <button class="lan-text-button danger-text" @click="action(() => lan.forget(peer.id))" :disabled="busy">Remove {{ peer.name }}</button>
                <p v-if="peer.error" class="lan-error">{{ peer.error }}</p>
              </article>
              <small>Remove stops sharing with that computer here and prevents automatic reintroduction. Other computers keep their approvals. Explicitly pair again to reconnect.</small>
            </section>
          </div>
          <div class="lan-column">
            <section class="lan-card" aria-label="Add a computer">
              <h2><Plus :size="19" />Add a computer</h2>
              <ol class="lan-steps"><li><strong>Enable sharing</strong><span>Turn it on and save on both computers.</span></li><li><strong>Join a shared group</strong><span>Pair one computer to approve its shared group.</span></li><li><strong>Copy and sync</strong><span>Copies appear on paired computers automatically.</span></li></ol>
              <div v-if="sharing" class="lan-pairing">
                <div class="lan-tabs" role="tablist" aria-label="Pairing method" @keydown="tabKey">
                  <button id="lan-invite-tab" role="tab" :aria-selected="pairingMode === 'invite'" :tabindex="pairingMode === 'invite' ? 0 : -1" aria-controls="lan-invite-panel" @click="pairingMode = 'invite'">Create a code</button>
                  <button id="lan-join-tab" role="tab" :aria-selected="pairingMode === 'join'" :tabindex="pairingMode === 'join' ? 0 : -1" aria-controls="lan-join-panel" @click="pairingMode = 'join'">Use a code</button>
                </div>
                <div v-show="pairingMode === 'invite'" id="lan-invite-panel" role="tabpanel" aria-labelledby="lan-invite-tab">
                  <p>Create a code here and send it to the other computer. Keep this page open to approve its request.</p>
                  <label>This computer's address<input v-model="endpoint" aria-label="This computer's address" placeholder="192.168.1.20:45877" :disabled="busy" /></label>
                  <small>Use a reachable LAN or Tailscale IPv4 address and port. For Tailscale, enter this computer's 100.x address.</small>
                  <button class="primary-button" @click="action(async () => { invitation = await lan.invite(endpoint); message = 'Copy this code to the other computer. Approve its request here, then finish pairing there.'; })" :disabled="busy || !endpoint.trim()">Create pairing code<ArrowRight :size="15" /></button>
                  <label v-if="invitation">Pairing code<textarea :value="invitation" aria-label="Pairing code" readonly rows="3" /></label>
                  <small v-if="invitation">Expires after 5 minutes. Share only with the computer you intend to pair.</small>
                </div>
                <div v-show="pairingMode === 'join'" id="lan-join-panel" role="tabpanel" aria-labelledby="lan-join-tab">
                  <p>Paste a code created on the other computer. After connecting, approve this computer there, then choose Finish pairing here.</p>
                  <label>Code from the other computer<textarea v-model="incoming" aria-label="Code from the other computer" placeholder="scpair1:…" :disabled="busy" rows="3" /></label>
                  <details class="lan-details"><summary>Use another address</summary><label>Address override (optional)<input v-model="override" aria-label="Address override" placeholder="Use the code's address" :disabled="busy" /></label><small>Use the other computer's LAN or Tailscale IPv4 address and port.</small></details>
                  <button class="primary-button" @click="pair" :disabled="busy || !incoming.trim()">{{ waiting ? 'Finish pairing' : 'Connect with code' }}<ArrowRight :size="15" /></button>
                </div>
              </div>
              <p v-else class="lan-enable-note">Enable and save LAN sharing on this computer to create or use a code.</p>
            </section>
            <details class="lan-card lan-help"><summary>Connection help & nearby discovery</summary>
              <p><strong>On a LAN:</strong> allow SuperClipboard through the firewall and use a reachable IPv4 address with its TCP port.</p>
              <p><strong>On Tailscale:</strong> use numeric 100.x IPv4 addresses on both computers. The current listener uses IPv4; MagicDNS names are not supported.</p>
              <p>Discovery is optional. If it finds no computers, use a code and enter an address manually.</p>
              <button class="secondary-button" @click="action(async () => { discovered = await lan.discover(); message = discovered.length ? 'Nearby computers found' : 'No computers found. Use a pairing code and enter an address if discovery is blocked.'; })" :disabled="busy || !sharing">Find nearby computers</button>
              <p v-for="peer in discovered" :key="peer.id">{{ peer.name }} · {{ peer.address }} · pairing code required</p>
            </details>
          </div>
        </div>
        <p class="lan-privacy"><ShieldCheck :size="17" />Connections are encrypted and verified with paired device keys. Local-only clips stay excluded. Offline computers catch up when reachable; Sync now also checks for missed history.</p>
      </template>
    </template>
  </div>
</template>

<style scoped>
.lan-content{font-size:14px;line-height:1.5;max-width:1080px;margin:0 auto;color:var(--code)}
.lan-intro,.lan-browser-note{color:var(--muted);margin:0 0 16px;max-width:780px}.lan-layout{display:grid;grid-template-columns:minmax(260px,.9fr) minmax(320px,1.1fr);gap:20px;align-items:start}.lan-column{display:flex;flex-direction:column;gap:20px;min-width:0}.lan-card{border:1px solid var(--line);border-radius:10px;background:var(--surface);padding:20px;min-width:0}.lan-card h2{font-size:17px;font-weight:600;display:flex;align-items:center;gap:9px;margin:0 0 12px;color:var(--text)}.lan-card p{margin:10px 0;color:var(--muted)}.lan-card-heading{display:flex;align-items:center;justify-content:space-between;gap:8px}.lan-state,.lan-count{font-size:12px;border-radius:5px;background:var(--sidebar);padding:3px 7px;color:var(--muted);white-space:nowrap}.lan-state.enabled{background:var(--accent-soft);color:var(--accent)}.lan-count{margin-left:auto}.lan-content label{display:flex;flex-direction:column;gap:7px;margin:12px 0;font-weight:500}.lan-content .lan-check{flex-direction:row;align-items:start;gap:10px;font-weight:400}.lan-check input{margin:4px 0 0;accent-color:var(--primary)}.lan-content input:not([type=checkbox]),.lan-content textarea{background:var(--bg);color:var(--text);border:1px solid var(--line);border-radius:6px;padding:9px;width:100%;min-width:0;font:inherit}.lan-content textarea{resize:vertical;overflow-wrap:anywhere}.lan-content small{display:block;color:var(--muted);font-size:12px;margin:5px 0;line-height:1.6}.lan-content .primary-button,.lan-content .secondary-button{font-size:13px;padding:9px 12px;max-width:100%;white-space:normal}.lan-details{border-top:1px solid var(--line);padding-top:10px;margin:14px 0}.lan-content summary{cursor:pointer;color:var(--code);font-size:13px;font-weight:500}.lan-content summary:focus-visible{outline:2px solid var(--focus);outline-offset:4px}.lan-details[open]{padding-bottom:6px}.lan-empty small{margin-top:7px}.lan-peer+.lan-peer{border-top:1px solid var(--line);padding-top:18px;margin-top:18px}.lan-peer>strong,.lan-peer>code{display:block;overflow-wrap:anywhere}.lan-peer>code{font-size:12px;color:var(--muted);margin:6px 0 12px}.lan-sync{width:100%}.lan-text-button{padding:0;background:transparent;font-size:12px}.lan-steps{list-style:none;padding:0;margin:0 0 14px;counter-reset:pairing-step;display:flex;flex-direction:column;gap:8px}.lan-steps li{display:grid;grid-template-columns:24px 1fr;column-gap:10px;counter-increment:pairing-step}.lan-steps li::before{content:counter(pairing-step);grid-row:1/3;background:var(--accent-soft);color:var(--accent);border-radius:50%;width:24px;height:24px;display:grid;place-items:center;font-size:12px}.lan-steps strong{font-weight:500;color:var(--text)}.lan-steps span{color:var(--muted);font-size:12px}.lan-pairing{border-top:1px solid var(--line);padding-top:12px}.lan-tabs{display:flex;border-bottom:1px solid var(--line);gap:20px;margin-bottom:12px}.lan-tabs button{padding:0 0 9px;background:transparent;font-size:13px;color:var(--muted);border-bottom:2px solid transparent}.lan-tabs button[aria-selected=true]{color:var(--accent);border-color:var(--accent);font-weight:600}.lan-pairing [role=tabpanel]>p{font-size:13px;line-height:1.6}.lan-enable-note{padding:12px;border-radius:6px;background:var(--accent-soft);font-size:13px}.lan-help p{font-size:13px}.lan-help[open]>summary{margin-bottom:14px}.lan-feedback{position:sticky;top:-1px;z-index:1;background:var(--raised);border:1px solid var(--line);border-radius:7px;padding:10px 14px;margin-bottom:16px;overflow-wrap:anywhere}.lan-feedback p{margin:0}.lan-error{color:var(--error)!important;overflow-wrap:anywhere}.lan-requests{margin-bottom:20px}.lan-request{border-top:1px solid var(--line);padding-top:14px;margin-top:14px}.lan-key{display:block;font-size:12px;overflow-wrap:anywhere;margin:10px 0}.lan-request .button-group{flex-wrap:wrap;gap:8px}.lan-privacy{font-size:12px;color:var(--muted);display:flex;align-items:start;gap:9px;margin:18px 0 0}.lan-privacy svg{margin-top:2px}
.lan-peer{overflow-wrap:anywhere}
@media(max-width:1040px){.lan-layout{grid-template-columns:minmax(240px,.9fr) minmax(280px,1.1fr);gap:16px}.lan-column{gap:16px}.lan-card{padding:16px}}
@media(max-width:900px){.lan-layout{grid-template-columns:1fr}.lan-intro{margin-bottom:16px}.lan-card-heading{flex-wrap:wrap}.lan-steps{gap:10px}}
</style>
