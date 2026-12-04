import { useCallback, useEffect, useState } from 'react';
import { Check, Download, LockKeyhole, RefreshCw, ShieldCheck, X } from 'lucide-react';
import {
  checkUpdate,
  installUpdate,
  rotateCode,
  stopHost,
  submitConsent,
  updateDevice,
  type DeviceUpdatePatch,
} from './api';
import { ConnectForm } from './components/ConnectForm';
import { ConsentModal } from './components/ConsentModal';
import { DeviceList } from './components/DeviceList';
import { RemoteSessionView } from './components/RemoteSessionView';
import { SettingsModal } from './components/SettingsModal';
import { Sidebar } from './components/Sidebar';
import { useRemoteSession } from './hooks/useRemoteSession';
import { useStatusPolling } from './hooks/useStatusPolling';
import { HOST_PORT, type Device, type UpdateInfo } from './types';

export function App() {
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [address, setAddress] = useState('');
  const [code, setCode] = useState('');
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [files, setFiles] = useState<string[] | null>(null);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updating, setUpdating] = useState(false);

  const { status, refresh } = useStatusPolling(setError);

  const clearFiles = useCallback(() => setFiles(null), []);

  const session = useRemoteSession({
    onError: setError,
    onSessionEnded: clearFiles,
    onConnected: refresh,
  });

  useEffect(() => {
    let mounted = true;
    const pollUpdates = () => {
      void checkUpdate()
        .then((info) => {
          if (mounted) {
            setUpdateInfo(info);
          }
        })
        .catch(() => {
          // Silent on background checks so offline LAN environments are never disturbed.
        });
    };

    pollUpdates();
    const timer = setInterval(pollUpdates, 30 * 60 * 1000);
    return () => {
      mounted = false;
      clearInterval(timer);
    };
  }, []);

  const runAction = useCallback(
    async (action: () => Promise<unknown>) => {
      try {
        setError('');
        await action();
        await refresh();
      } catch (err) {
        setError(String(err));
      }
    },
    [refresh],
  );

  const handleCopy = (value: string) =>
    runAction(async () => {
      await navigator.clipboard.writeText(value);
      setNotice('Copiado al portapapeles');
    });

  const handleConnect = async () => {
    const connected = await session.connect(code, address);
    if (connected) {
      setCode('');
    }
  };

  const handleUpdateDevice = (device: Device, patch: DeviceUpdatePatch) =>
    runAction(() => updateDevice(device.address, patch));

  const handleCheckUpdate = async () => {
    setCheckingUpdate(true);
    setError('');
    try {
      const info = await checkUpdate();
      setUpdateInfo(info);
      if (info.available && info.installable) {
        setNotice(`Nueva actualización disponible: v${info.latest_version}`);
      } else if (info.available) {
        setNotice(`Hay una nueva versión (v${info.latest_version}), pero sin instalador publicado aún.`);
      } else {
        setNotice(`Ya tienes la última versión (v${info.current_version}).`);
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleInstallUpdate = async () => {
    if (!updateInfo?.available || !updateInfo.installable) return;
    setUpdating(true);
    setError('');
    try {
      await installUpdate();
    } catch (err) {
      setError(String(err));
      setUpdating(false);
    }
  };

  return (
    <div className="app">
      <Sidebar
        status={status}
        onCopy={handleCopy}
        onRotateCode={() => void runAction(rotateCode)}
        onOpenSettings={() => setSettingsOpen(true)}
      />

      <main>
        <header>
          <span className="eyebrow">ESPACIO DE TRABAJO</span>
          <div className="badge">
            <LockKeyhole size={13} /> Acceso autorizado
          </div>
        </header>

        <ConnectForm
          address={address}
          code={code}
          connecting={session.connecting}
          disabled={session.connecting || !!session.permissions || !status}
          onAddressChange={setAddress}
          onCodeChange={setCode}
          onSubmit={() => void handleConnect()}
        />

        {error && (
          <div role="alert" className="alert">
            <span>{error}</span>
            <button title="Cerrar error" onClick={() => setError('')}>
              <X size={16} />
            </button>
          </div>
        )}

        {notice && (
          <div role="status" className="notice">
            <Check size={16} />
            {notice}
            <button title="Cerrar aviso" onClick={() => setNotice('')}>
              <X size={16} />
            </button>
          </div>
        )}

        {updateInfo?.available && updateInfo.installable && (
          <div className="update-banner">
            <Download size={16} />
            <span>
              Actualización disponible: <b>v{updateInfo.latest_version}</b>
            </span>
            <button className="primary" disabled={updating} onClick={() => void handleInstallUpdate()}>
              <Download size={15} />
              {updating ? 'Descargando e instalando…' : 'Actualizar ahora'}
            </button>
          </div>
        )}

        {status?.active && (
          <div className="active-banner">
            <span className="dot green" />
            <b>Están accediendo a este equipo</b>
            <span>{status.active}</span>
            <button className="danger" onClick={() => void runAction(stopHost)}>
              Finalizar y recuperar control
            </button>
          </div>
        )}

        <DeviceList
          devices={status?.devices ?? []}
          onSelectAddress={(nextAddress) => {
            setAddress(nextAddress);
            setNotice('Introduce el código actual del receptor para conectar.');
          }}
          onUpdateDevice={(device, patch) => void handleUpdateDevice(device, patch)}
        />

        <div className="bottom-note">
          <ShieldCheck size={18} />
          <div>
            <b>Privado desde el primer momento</b>
            <span>Sin cuentas, sin rastreadores y sin un servidor comercial obligatorio.</span>
          </div>
          <span className="preview">VISTA PREVIA LAN</span>
        </div>
      </main>

      <footer>
        <span>
          <span className={`dot ${status?.listening ? 'green' : ''}`} />
          {status?.listening ? `Receptor activo · TCP ${HOST_PORT}` : 'Receptor inactivo'}
        </span>
        <span>Servidor: conexión directa</span>
        {updateInfo?.available && updateInfo.installable ? (
          <button className="primary" disabled={updating} onClick={() => void handleInstallUpdate()}>
            <Download size={14} />
            {updating ? 'Actualizando…' : `Actualizar a v${updateInfo.latest_version}`}
          </button>
        ) : (
          <button disabled={checkingUpdate} onClick={() => void handleCheckUpdate()}>
            <RefreshCw size={14} />
            {checkingUpdate ? 'Comprobando…' : 'Buscar actualizaciones'}
          </button>
        )}
        <span className="version">NexusDesk {updateInfo?.current_version ?? '0.1.2'}</span>
      </footer>

      {status?.pending && (
        <ConsentModal
          pending={status.pending}
          onDecision={(granted) => void runAction(() => submitConsent(granted))}
        />
      )}

      {settingsOpen && (
        <SettingsModal
          inbox={status?.inbox}
          updateInfo={updateInfo}
          checkingUpdate={checkingUpdate}
          updating={updating}
          onCheckUpdate={() => void handleCheckUpdate()}
          onInstallUpdate={() => void handleInstallUpdate()}
          onRotateCode={() => void runAction(rotateCode)}
          onClose={() => setSettingsOpen(false)}
        />
      )}

      {session.permissions && (
        <RemoteSessionView
          address={session.remoteAddress || address}
          inbox={status?.inbox}
          permissions={session.permissions}
          hasFrame={session.hasFrame}
          stats={session.stats}
          inputEnabled={session.inputEnabled}
          error={error}
          notice={notice}
          files={files}
          canvasRef={session.canvasRef}
          sessionRef={session.sessionRef}
          onClearError={() => setError('')}
          onSetFiles={setFiles}
          onSetNotice={setNotice}
          onRun={runAction}
          onToggleInput={session.toggleInput}
          onReleaseInput={session.releaseInput}
          onPointer={session.handlePointer}
          onKey={session.handleKey}
          onDisconnect={() => void runAction(session.disconnect)}
        />
      )}
    </div>
  );
}
