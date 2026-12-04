import { Download, FolderUp, X } from 'lucide-react';

interface FileTransferModalProps {
  files: string[];
  inbox?: string;
  busy: boolean;
  notice: string;
  error: string;
  onSendFile: () => void;
  onReceiveFile: (name: string) => void;
  onClose: () => void;
}

export function FileTransferModal({
  files,
  inbox,
  busy,
  notice,
  error,
  onSendFile,
  onReceiveFile,
  onClose,
}: FileTransferModalProps) {
  return (
    <div className="modal-backdrop">
      <section className="modal">
        <button className="modal-close" title="Cerrar archivos" onClick={onClose}>
          <X />
        </button>
        <h2>Intercambio de archivos</h2>

        <div className="file-panels">
          <div>
            <h3>Equipo local</h3>
            <p>Elige un archivo de hasta 1 MiB.</p>
            <button className="primary" disabled={busy} onClick={onSendFile}>
              <FolderUp size={17} />
              {busy ? 'Transfiriendo…' : 'Seleccionar y enviar'}
            </button>
            <p className="tiny">Recibidos: {inbox}</p>
          </div>

          <div>
            <h3>Received remoto</h3>
            {files.length === 0 && <p className="muted">Carpeta vacía</p>}
            {files.map((name) => (
              <button
                className="file"
                disabled={busy}
                key={name}
                onClick={() => onReceiveFile(name)}
              >
                <Download size={15} />
                {name}
              </button>
            ))}
          </div>
        </div>

        {notice && <p className="notice">{notice}</p>}
        {error && <p className="alert">{error}</p>}
        <p className="tiny">
          Transferencias cifradas y verificadas con SHA-256. No se sobrescriben archivos
          existentes.
        </p>
      </section>
    </div>
  );
}
