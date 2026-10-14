import { invoke } from '@tauri-apps/api/core';
import type { IdentityPreview, RecoveryFilePreview, RecoveryOffer, RecoveryRequest } from '../domain/lan';
export const recovery = {
  previewIdentity: (path: string) => invoke<IdentityPreview>('recovery_preview_identity', { path }),
  stageIdentity: (path: string, identity: IdentityPreview) => invoke<void>('recovery_stage_identity', { path, id: identity.id, publicKey: identity.publicKey }),
  cancelIdentity: () => invoke<void>('recovery_cancel_identity'),
  restart: () => invoke<void>('recovery_restart'),
  previewFiles: (origin: string, offset = 0) => invoke<RecoveryFilePreview>('recovery_preview_files', { origin, offset }),
  recoverFiles: (preview: RecoveryFilePreview, selected: string[]) => invoke<RecoveryOffer>('recovery_files', { origin: preview.origin, selected, fingerprint: preview.fingerprint, offset: preview.offset }),
  stopClaim: (origin: string) => invoke<void>('recovery_stop_claim', { origin }),
  approve: (request: RecoveryRequest) => invoke<void>('recovery_approve', { source: request.source, key: request.key, origin: request.origin, version: request.version }),
  reject: (request: RecoveryRequest) => invoke<void>('recovery_reject', { source: request.source, origin: request.origin, version: request.version }),
  removeRoute: (origin: string) => invoke<void>('recovery_remove_route', { origin }),
};
