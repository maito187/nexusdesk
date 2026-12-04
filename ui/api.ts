import { invoke } from '@tauri-apps/api/core';
import type { Frame, Permissions, RemoteInputMessage, Status } from './types';

export const fetchStatus = (): Promise<Status> => invoke<Status>('status');

export const rotateCode = (): Promise<void> => invoke('rotate_code');

export const submitConsent = (permissions: Permissions | null): Promise<void> =>
  invoke('consent', { permissions });

export const startHost = (): Promise<void> => invoke('start_host');

export const stopHost = (): Promise<void> => invoke('stop_host');

export const connectViewer = (address: string, code: string): Promise<Permissions> =>
  invoke<Permissions>('connect', { address, code });

export const disconnectViewer = (): Promise<void> => invoke('disconnect');

export const fetchFrame = (): Promise<Frame> => invoke<Frame>('frame');

export const sendHeartbeat = (): Promise<void> => invoke('heartbeat');

export const sendRemoteInput = (message: RemoteInputMessage): Promise<void> =>
  invoke('remote_input', { message });

export const transferFile = (receive: string | null): Promise<string> =>
  invoke<string>('transfer', { receive });

export const listRemoteFiles = (): Promise<string[]> =>
  invoke<string[]>('list_remote_files');

export const syncClipboard = (send: boolean): Promise<void> =>
  invoke('clipboard', { send });

export interface DeviceUpdatePatch {
  name?: string | null;
  favorite?: boolean | null;
  delete?: boolean;
}

export const updateDevice = (address: string, patch: DeviceUpdatePatch): Promise<void> =>
  invoke('device_update', {
    address,
    name: patch.name ?? null,
    favorite: patch.favorite ?? null,
    delete: patch.delete ?? false,
  });
