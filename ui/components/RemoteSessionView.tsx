import { useState } from 'react';
import type React from 'react';
import {
  Check,
  Clipboard,
  Download,
  FolderUp,
  Keyboard,
  Lock,
  Maximize,
  Monitor,
  MoreHorizontal,
  Mouse,
  ShieldCheck,
  X,
} from 'lucide-react';
import { listRemoteFiles, syncClipboard, transferFile } from '../api';
import { SHORT_PERMISSION_LABELS, type Permissions, type SessionStats } from '../types';
import { FileTransferModal } from './FileTransferModal';

interface RemoteSessionViewProps {
  address: string;
  inbox?: string;
  permissions: Permissions;
  hasFrame: boolean;
  stats: SessionStats;
  inputEnabled: boolean;
  error: string;
  notice: string;
  files: string[] | null;
  canvasRef: React.RefObject<HTMLCanvasElement | null>;
  sessionRef: React.RefObject<HTMLDivElement | null>;
  onClearError: () => void;
  onSetFiles: (files: string[] | null) => void;
  onSetNotice: (notice: string) => void;
  onRun: (action: () => Promise<unknown>) => Promise<void>;
  onToggleInput: () => void;
  onReleaseInput: () => void;
  onPointer: (
    event: React.MouseEvent<HTMLCanvasElement>,
    button?: number | null,
    down?: boolean,
    wheel?: number,
  ) => void;
  onKey: (event: React.KeyboardEvent, down: boolean) => void;
  onDisconnect: () => void;
}

export function RemoteSessionView({
  address,
  inbox,
  permissions,
  hasFrame,
  stats,
  inputEnabled,
  error,
  notice,
  files,
  canvasRef,
  sessionRef,
  onClearError,
  onSetFiles,
  onSetNotice,
  onRun,
  onToggleInput,
  onReleaseInput,
  onPointer,
  onKey,
  onDisconnect,
}: RemoteSessionViewProps) {
  const [collapsed, setCollapsed] = useState(false);
  const [busy, setBusy] = useState(false);

  const permissionEntries = Object.entries(SHORT_PERMISSION_LABELS) as [
    keyof Permissions,
    string,
  ][];

  const toggleFullscreen = () =>
    onRun(async () => {
      if (document.fullscreenElement) {
        await document.exitFullscreen();
      } else {
        await sessionRef.current?.requestFullscreen();
      }
    });

  const handleSendFile = () =>
    onRun(async () => {
      setBusy(true);
      try {
        onSetNotice(await transferFile(null));
        onSetFiles(await listRemoteFiles());
      } finally {
        setBusy(false);
      }
    });

  const handleReceiveFile = (name: string) =>
    onRun(async () => {
      setBusy(true);
      try {
        onSetNotice(await transferFile(name));
      } finally {
        setBusy(false);
      }
    });

  return (
    <div className="session" ref={sessionRef}>
      <div className="session-toolbar">
        <Monitor size={18} />
        <b>{address}</b>
        <span className="badge">
          <span className="dot green" />
          Directa cifrada
        </span>

        {!collapsed && (
          <>
            <button title="Pantalla completa" onClick={toggleFullscreen}>
              <Maximize size={17} />
            </button>
            <button
              title="Activar o pausar entrada remota (Escape pausa)"
              className={inputEnabled ? 'selected' : ''}
              onClick={onToggleInput}
            >
              <Keyboard size={17} />
              <Mouse size={16} />
              {inputEnabled ? 'Entrada activa' : 'Entrada pausada'}
            </button>
            <button
              disabled={!permissions.files}
              onClick={() => onRun(async () => onSetFiles(await listRemoteFiles()))}
            >
              <FolderUp size={17} />
              Archivos
            </button>
            <button
              disabled={!permissions.clipboard}
              title="Enviar portapapeles local"
              onClick={() => onRun(() => syncClipboard(true))}
            >
              <Clipboard size={16} />
              Enviar texto
            </button>
            <button
              disabled={!permissions.clipboard}
              title="Recibir portapapeles remoto"
              onClick={() => onRun(() => syncClipboard(false))}
            >
              <Download size={16} />
              Texto
            </button>
          </>
        )}

        <button title="Contraer barra" onClick={() => setCollapsed((prev) => !prev)}>
          <MoreHorizontal size={19} />
        </button>
        <button className="danger" onClick={onDisconnect}>
          <X size={16} />
          Desconectar
        </button>
      </div>

      <div className="permissions-bar" aria-label="Permisos concedidos en esta sesión">
        <span className="permissions-title">
          <ShieldCheck size={14} /> Permisos concedidos:
        </span>
        {permissionEntries.map(([key, label]) => {
          const allowed = permissions[key];
          return (
            <span
              key={key}
              className={`perm-pill ${allowed ? 'allowed' : 'denied'}`}
              title={allowed ? `${label}: permitido` : `${label}: sin permiso`}
            >
              {allowed ? <Check size={12} /> : <Lock size={12} />}
              {label}
            </span>
          );
        })}
      </div>

      {error && (
        <div className="alert">
          {error}
          <button onClick={onClearError}>
            <X size={16} />
          </button>
        </div>
      )}

      <div
        className="screen-container"
        tabIndex={0}
        onKeyDown={(event) => onKey(event, true)}
        onKeyUp={(event) => onKey(event, false)}
        onBlur={onReleaseInput}
        onContextMenu={(event) => event.preventDefault()}
      >
        {permissions.screen ? (
          <>
            <canvas
              ref={canvasRef}
              className={hasFrame ? '' : 'hidden'}
              style={
                stats.width > 0 && stats.height > 0
                  ? { aspectRatio: `${stats.width} / ${stats.height}` }
                  : undefined
              }
              aria-label="Escritorio remoto en tiempo real"
              onMouseMove={onPointer}
              onMouseDown={(event) => {
                event.preventDefault();
                event.currentTarget.parentElement?.focus();
                onPointer(event, event.button, true);
              }}
              onMouseUp={(event) => onPointer(event, event.button, false)}
              onMouseLeave={onReleaseInput}
              onWheel={(event) => onPointer(event, null, false, event.deltaY > 0 ? -120 : 120)}
            />
            {!hasFrame && <p>Recibiendo pantalla…</p>}
          </>
        ) : (
          <p>El receptor no concedió acceso a la pantalla.</p>
        )}
      </div>

      <div className="session-stats">
        <span>{stats.fps.toFixed(1)} FPS</span>
        <span>{stats.roundtripMs ?? '—'} ms ida/vuelta</span>
        <span>{stats.width > 0 ? `${stats.width} × ${stats.height}` : '—'}</span>
        <span>GDI · JPEG nítido</span>
        <span>{stats.rateMbps.toFixed(2)} Mbps</span>
        <span>Escape: pausar entrada</span>
      </div>

      {files && (
        <FileTransferModal
          files={files}
          inbox={inbox}
          busy={busy}
          notice={notice}
          error={error}
          onSendFile={handleSendFile}
          onReceiveFile={handleReceiveFile}
          onClose={() => onSetFiles(null)}
        />
      )}
    </div>
  );
}
