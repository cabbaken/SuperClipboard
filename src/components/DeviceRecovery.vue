<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { open } from '@tauri-apps/plugin-dialog';
import { recovery } from '../adapters/recovery';
import type { IdentityPreview, LanStatus, RecoveryFilePreview } from '../domain/lan';
const props = defineProps<{ status: LanStatus }>();
const emit = defineEmits<{ refresh: [] }>();
const working = ref(false); const error = ref(''); const message = ref('');
const path = ref(''); const identity = ref<IdentityPreview>(); const stopped = ref(false);
const origin = ref(''); const files = ref<RecoveryFilePreview>(); const confirmed = ref(false);
const selected = ref<string[]>([]);
const state = computed(() => props.status.recovery);
const name = (id: string) => props.status.peers.find(p => p.id === id)?.name || id;
watch(origin, () => { files.value = undefined; confirmed.value = false; selected.value = []; });
async function review(offset = 0) {
  await action(async () => { confirmed.value = false; selected.value = []; files.value = undefined; files.value = await recovery.previewFiles(origin.value, offset); });
}
async function action(task: () => Promise<void>) {
  if (working.value) return;
  working.value = true; error.value = ''; message.value = '';
  try { await task(); emit('refresh'); } catch (e) { error.value = String(e); } finally { working.value = false; }
}
async function chooseOriginal() {
  await action(async () => {
    const selected = await open({ multiple: false, title: 'Choose the original data/history.sqlite3', filters: [{ name: 'Original history database', extensions: ['sqlite3'] }] });
    if (!selected || Array.isArray(selected)) return;
    identity.value = undefined; stopped.value = false; path.value = selected;
    identity.value = await recovery.previewIdentity(selected);
  });
}
</script>
<template>
  <section v-if="state?.requests.length" class="recovery-requests" aria-label="Device recovery approvals">
    <h2>Approve a replacement device</h2>
    <p>These paired computers request access to files from an old device identity. Approve only a replacement you recognize. Approval retires the old identity here; each other computer approves separately.</p>
    <article v-for="request in state.requests" :key="`${request.source}:${request.origin}:${request.version}`">
      <strong>{{ name(request.source) }} · {{ request.count }} file clips</strong>
      <small>Old device ID</small><code>{{ request.origin }}</code>
      <small>Replacement device ID</small><code>{{ request.source }}</code>
      <small>Verified replacement key</small><code>{{ request.key }}</code>
      <div class="recovery-buttons"><button class="primary-button" :disabled="working || !status.config.enabled" @click="action(async () => { await recovery.approve(request); message = 'Replacement approved on this computer'; })">Approve replacement from {{ name(request.source) }}</button><button class="secondary-button" :disabled="working" @click="action(() => recovery.reject(request))">Reject replacement</button></div>
      <small v-if="!status.config.enabled">Enable and save LAN sharing before approving the replacement.</small>
    </article>
  </section>
  <details class="recovery-panel">
    <summary>Recover this device</summary>
    <p>Use this after moving to a fresh data folder or importing history. Current clips and their original device IDs are preserved.</p>
    <small>Current device ID</small><code>{{ status.deviceId }}</code>
    <section v-if="state?.restartRequired" aria-label="Recovery awaiting restart">
      <strong>Identity recovery is ready for restart.</strong>
      <p>The current identity stays active until restart. Keep the original installation closed.</p>
      <div class="recovery-buttons"><button class="primary-button" :disabled="working" @click="action(() => recovery.restart())">Restart to recover identity</button><button class="secondary-button" :disabled="working" @click="action(() => recovery.cancelIdentity())">Cancel identity recovery</button></div>
    </section>
    <template v-else>
      <section aria-label="Restore original identity">
        <h3>Original data folder available</h3>
        <p>Select its <code>data/history.sqlite3</code>. Only the device ID and key are restored into this installation at restart. Its history is not imported, and current history stays here. History archives do not contain an identity.</p>
        <button class="secondary-button" :disabled="working" @click="chooseOriginal">Choose original database</button>
        <div v-if="identity" class="recovery-preview" role="region" aria-label="Original identity preview">
          <small>Original device ID</small><code>{{ identity.id }}</code><small>Original device key</small><code>{{ identity.publicKey }}</code>
          <p>{{ identity.matchingClips }} current clips match this identity. Existing approvals recognize the restored key; local removal still requires explicit re-pairing.</p>
          <label class="recovery-check"><input type="checkbox" v-model="stopped" :disabled="working" />The original installation is closed and will stay closed.</label>
          <button class="primary-button" :disabled="working || !stopped" @click="action(async () => { await recovery.stageIdentity(path, identity!); identity = undefined; message = 'Restart to apply the original identity'; })">Prepare identity recovery</button>
        </div>
      </section>
      <section aria-label="Recover without original identity">
        <h3>Original identity unavailable</h3>
        <p>Select the old device ID from imported file clips. Review files present on this computer, then approve this replacement on every paired computer that needs those old files. Names and IP addresses do not establish ownership.</p>
        <label>Old device ID<select v-model="origin" aria-label="Old device ID" :disabled="working"><option value="">Choose an identity</option><option v-for="candidate in state?.candidates || []" :key="candidate.origin" :value="candidate.origin">{{ candidate.origin }} · {{ candidate.count }} file clips</option></select></label>
        <small v-if="!state?.candidates.length">Import the old history first to list its file identities.</small>
        <button class="secondary-button" :disabled="working || !origin" @click="review()">Review local files</button>
        <div v-if="files" class="recovery-preview" role="region" aria-label="Local file recovery preview">
          <strong>{{ files.available }} available file {{ files.available === 1 ? 'clip' : 'clips' }} · {{ files.unavailable }} unavailable</strong>
          <p>Select only file clips that belong to this computer. All paths for each clip are shown. Later imported or synced clips require another review. Existing recovered clips stay available.</p>
          <small>Showing {{ files.offset + 1 }}–{{ files.offset + files.clips.length }} of {{ files.total }} clips</small>
          <article v-for="clip in files.clips" :key="clip.id" class="recovery-file">
            <label class="recovery-check"><input type="checkbox" v-model="selected" :value="clip.id" :disabled="working || !!clip.error" :aria-label="`Select file clip ${clip.paths[0] || clip.id}`" /><span>{{ clip.paths.length }} {{ clip.paths.length === 1 ? 'path' : 'paths' }}</span></label>
            <code v-for="(filePath, index) in clip.paths" :key="index">{{ filePath }}</code><p v-if="clip.error" class="recovery-error">{{ clip.error }}</p>
          </article>
          <div class="recovery-buttons"><button class="secondary-button" :disabled="working || !files.offset" @click="review(files.offset - 50)">Previous recovery page</button><button class="secondary-button" :disabled="working || files.offset + files.clips.length >= files.total" @click="review(files.offset + 50)">Next recovery page</button></div>
          <small>{{ selected.length }} {{ selected.length === 1 ? 'clip selected' : 'clips selected' }} on this page</small>
          <label class="recovery-check"><input type="checkbox" v-model="confirmed" :disabled="working" />I recognize this old identity and these are this computer's original files.</label>
          <button class="primary-button" :disabled="working || !confirmed || !selected.length" @click="action(async () => { await recovery.recoverFiles(files!, selected); files = undefined; confirmed = false; selected = []; message = 'Selected local files recovered. Review more pages if needed, then enable sharing and approve this replacement on the other computers.'; })">Recover reviewed files</button>
        </div>
      </section>
    </template>
    <section v-if="state?.claims.length" aria-label="Recovered file identities"><h3>Recovered file identities</h3><article v-for="claim in state.claims" :key="claim.origin"><code>{{ claim.origin }}</code><small>{{ claim.count }} reviewed file {{ claim.count === 1 ? 'clip' : 'clips' }}</small><button class="secondary-button" :disabled="working" @click="action(() => recovery.stopClaim(claim.origin))">Stop recovery for {{ claim.origin }}</button></article></section>
    <section v-if="state?.routes.length" aria-label="Approved replacement devices"><h3>Approved replacements here</h3><article v-for="route in state.routes" :key="route.origin"><code>{{ route.origin }}</code><small>Files served by {{ name(route.source) }}</small><button class="secondary-button" :disabled="working" @click="action(() => recovery.removeRoute(route.origin))">Remove replacement for {{ route.origin }}</button></article></section>
  </details>
  <p v-if="state?.error" class="recovery-error" role="alert">{{ state.error }}</p>
  <p v-if="working" role="status">Checking recovery…</p><p v-else-if="message" role="status">{{ message }}</p><p v-if="error" role="alert" class="recovery-error">{{ error }}</p>
</template>
<style scoped>
.recovery-panel{border-top:1px solid var(--line);margin-top:18px;padding-top:12px}.recovery-panel summary{cursor:pointer;font-weight:500}.recovery-panel section,.recovery-requests article{margin-top:16px;padding-top:12px;border-top:1px solid var(--line)}h2{font-size:17px}h3{font-size:14px;margin:0 0 8px}p{color:var(--muted);font-size:13px;overflow-wrap:anywhere}small{display:block;color:var(--muted);font-size:12px;margin:7px 0}code{display:block;font-size:12px;overflow-wrap:anywhere;white-space:normal}p code{display:inline}label{display:block;margin:12px 0}select{display:block;background:var(--bg);color:var(--text);padding:8px;border:1px solid var(--line);border-radius:6px;width:100%;min-width:0;font:inherit;font-size:12px}.recovery-check{display:flex;align-items:start;gap:8px;font-size:13px}.recovery-check input{accent-color:var(--primary);margin-top:4px}.recovery-buttons{display:flex;flex-wrap:wrap;gap:8px;margin-top:12px}button{max-width:100%;font-size:13px;white-space:normal;overflow-wrap:anywhere}.recovery-preview{margin-top:12px;border-left:2px solid var(--line);padding-left:12px}.recovery-error{color:var(--error)}summary:focus-visible{outline:2px solid var(--focus);outline-offset:4px}
</style>
