export type Permissions = {
  screen: boolean;
  keyboard: boolean;
  mouse: boolean;
  files: boolean;
  clipboard: boolean;
};

export type Device = {
  address: string;
  name: string;
  last_seen: string;
  favorite: boolean;
};

export type PendingRequest = {
  name: string;
  peer: string;
};

export type Status = {
  id: string;
  code: string;
  local_ips: string[];
  listening: boolean;
  pending: PendingRequest | null;
  active: string | null;
  inbox: string;
  devices: Device[];
};

export type FramePacket = {
  blob: Blob;
  width: number;
  height: number;
  roundtrip_ms: number;
  jpeg_bytes: number;
};

export type SessionStats = {
  fps: number;
  rateMbps: number;
  roundtripMs: number | null;
  width: number;
  height: number;
};

export type ConnectResult = {
  permissions: Permissions;
  address: string;
};

export type UpdateInfo = {
  current_version: string;
  latest_version: string;
  release_name: string;
  notes: string;
  download_url: string | null;
  asset_name: string | null;
  asset_size: number | null;
  release_url: string;
  available: boolean;
};

export type DeviceTab = 'Recientes' | 'Favoritos' | 'Todos los dispositivos';

export type RemoteInputMessage =
  | {
      type: 'Key';
      data: { vk: number; down: boolean };
    }
  | {
      type: 'Pointer';
      data: {
        x: number;
        y: number;
        button: number | null;
        down: boolean;
        wheel: number;
      };
    };

export const HOST_PORT = 47990;

export const INITIAL_PERMISSIONS: Permissions = {
  screen: true,
  keyboard: false,
  mouse: false,
  files: false,
  clipboard: false,
};

export const PERMISSION_LABELS: Record<keyof Permissions, string> = {
  screen: 'Ver mi pantalla',
  keyboard: 'Controlar mi teclado',
  mouse: 'Controlar mi ratón',
  files: 'Intercambiar archivos en Received',
  clipboard: 'Leer y escribir mi portapapeles',
};

export const SHORT_PERMISSION_LABELS: Record<keyof Permissions, string> = {
  screen: 'Pantalla',
  keyboard: 'Teclado',
  mouse: 'Ratón',
  files: 'Archivos',
  clipboard: 'Portapapeles',
};
