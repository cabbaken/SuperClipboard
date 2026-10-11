import { invoke } from '@tauri-apps/api/core';
import type { LanConfig, LanStatus, PairResult, SyncResult } from '../domain/lan';
export const lan = {
  status: () => invoke<LanStatus>('lan_status'),
  configure: (config: LanConfig) => invoke<void>('lan_configure', { config }),
  discover: () => invoke<{ id: string; name: string; address: string }[]>('lan_discover'),
  invite: (address: string) => invoke<string>('lan_invite', { address }),
  pair: (code: string, address: string) => invoke<PairResult>('lan_pair', { code, address }),
  approve: (id: string, key: string) => invoke<void>('lan_approve', { id, key }),
  reject: (id: string) => invoke<void>('lan_reject', { id }),
  forget: (id: string) => invoke<void>('lan_forget', { id }),
  address: (id: string, address: string) => invoke<void>('lan_address', { id, address }),
  sync: (id: string) => invoke<SyncResult>('lan_sync', { id }),
  deleteShared: (id: string) => invoke<void>('delete_shared_block', { id }),
};
