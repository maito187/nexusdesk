import { useCallback, useState } from 'react';
import { Check, LockKeyhole, Power, ShieldCheck, X } from 'lucide-react';
import {
  rotateCode,
  startHost,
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
import { HOST_PORT, type Device } from './types';

export function App() {
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [address, setAddress] = useState('');
  const [code, setCode] = useState('');
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [files, setFiles] = useState<string[] | null>(null);

  const { status, refresh } = useStatusPolling(setError);

  const clearFiles = useCallback(() => setFiles(null), []);

  const session = useRemoteSession({
    onError: setError,
    onSessionEnded: clearFiles,
    onConnected: refresh,
  });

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
    const connected = await session.connect(address, code);
    if (connected) {
      setCode('');
    }
  };

  const handleUpdateDevice = (device: Device, patch: DeviceUpdatePatch) =>
    runAction(() => updateDevice(device.address, patch));

  return (
    <div className="app">
      <Sidebar
        status={status}
        onCopy={handleCopy}
        onRotateCode={() => void runAction(rotateCode)}
        onToggleHost={() => void runAction(status?.listening ? stopHost : startHost)}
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
          {status?.listening ? `Receptor activo · TCP ${HOST_PORT}` : 'Receptor detenido'}
        </span>
        <span>Servidor: conexión directa</span>
        <button onClick={() => void runAction(status?.listening ? stopHost : startHost)}>
          <Power size={14} />
          {status?.listening ? 'Detener receptor' : 'Iniciar receptor'}
        </button>
        <span className="version">NexusDesk 0.1.0</span>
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
          onRotateCode={() => void runAction(rotateCode)}
          onClose={() => setSettingsOpen(false)}
        />
      )}

      {session.permissions && (
        <RemoteSessionView
          address={address}
          inbox={status?.inbox}
          permissions={session.permissions}
          frame={session.frame}
          fps={session.fps}
          rate={session.rate}
          inputEnabled={session.inputEnabled}
          error={error}
          notice={notice}
          files={files}
          screenRef={session.screenRef}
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
