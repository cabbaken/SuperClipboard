import { isTauri } from '@tauri-apps/api/core';
import { browserAdapter } from './browser';
import { desktopAdapter } from './desktop';

export const adapter = isTauri() ? desktopAdapter() : browserAdapter();
