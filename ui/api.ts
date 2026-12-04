import { invoke } from '@tauri-apps/api/core';
import type {
  ConnectResult,
  FramePacket,
  Permissions,
  RemoteInputMessage,
  Status,
  UpdateInfo,
} from './types';

export const fetchStatus = (): Promise<Status> => invoke<Status>('status');

export const rotateCode = (): Promise<void> => invoke('rotate_code');

export const submitConsent = (permissions: Permissions | null): Promise<void> =>
  invoke('consent', { permissions });

export const stopHost = (): Promise<void> => invoke('stop_host');

export const connectViewer = (code: string, address?: string): Promise<ConnectResult> =>
  invoke<ConnectResult>('connect', {
    address: address?.trim() ? address.trim() : null,
    code,
  });

export const disconnectViewer = (): Promise<void> => invoke('disconnect');

const FRAME_HEADER_BYTES = 12;

export const fetchFrame = async (): Promise<FramePacket | null> => {
  const buffer = await invoke<ArrayBuffer>('frame');
  if (buffer.byteLength === 0) {
    return null;
  }
  const view = new DataView(buffer);
  const width = view.getUint32(0, true);
  const height = view.getUint32(4, true);
  const roundtrip_ms = view.getUint32(8, true);
  const jpegSlice = buffer.slice(FRAME_HEADER_BYTES);
  return {
    blob: new Blob([jpegSlice], { type: 'image/jpeg' }),
    width,
    height,
    roundtrip_ms,
    jpeg_bytes: jpegSlice.byteLength,
  };
};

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

export const checkUpdate = (): Promise<UpdateInfo> => invoke<UpdateInfo>('check_update');

export const installUpdate = (downloadUrl: string, assetName: string): Promise<void> =>
  invoke('install_update', { downloadUrl, assetName });
