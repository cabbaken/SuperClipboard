export interface LanConfig { enabled: boolean; name: string; port: number; syncOnStartup: boolean }
export interface Peer { id: string; name: string; address: string; publicKey: string; lastSync: number | null; error: string; introducedBy?: string | null }
export interface Pending { id: string; name: string; address: string; publicKey: string; expires: number }
export interface RecoveryOffer { origin: string; version: string; count: number }
export interface RecoveryRequest extends RecoveryOffer { source: string; key: string }
export interface RecoveryRoute { origin: string; source: string; key: string; version: string }
export interface RecoveryStatus { candidates: { origin: string; count: number }[]; claims: RecoveryOffer[]; requests: RecoveryRequest[]; routes: RecoveryRoute[]; restartRequired: boolean; error?: string | null }
export interface IdentityPreview { id: string; publicKey: string; matchingClips: number }
export interface RecoveryFilePreview { origin: string; available: number; unavailable: number; examples: string[]; problems: string[]; fingerprint: string; total: number; offset: number; clips: { id: string; paths: string[]; error: string | null }[] }
export interface LanStatus { deviceId: string; config: LanConfig; addresses: string[]; peers: Peer[]; pending: Pending[]; running: boolean; message: string; recovery?: RecoveryStatus }
export interface PairResult { paired: boolean; id: string; name: string }
export interface SyncResult { received: number; sent: number }
