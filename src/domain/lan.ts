export interface LanConfig { enabled: boolean; name: string; port: number; syncOnStartup: boolean }
export interface Peer { id: string; name: string; address: string; publicKey: string; lastSync: number | null; error: string; introducedBy?: string | null }
export interface Pending { id: string; name: string; address: string; publicKey: string; expires: number }
export interface LanStatus { deviceId: string; config: LanConfig; addresses: string[]; peers: Peer[]; pending: Pending[]; running: boolean; message: string }
export interface PairResult { paired: boolean; id: string; name: string }
export interface SyncResult { received: number; sent: number }
