import { Download, RefreshCw, X } from 'lucide-react';
import { HOST_PORT, type UpdateInfo } from '../types';

interface SettingsModalProps {
  inbox?: string;
  updateInfo: UpdateInfo | null;
  checkingUpdate: boolean;
  updating: boolean;
  onCheckUpdate: () => void;
  onInstallUpdate: () => void;
  onRotateCode: () => void;
  onClose: () => void;
}

export function SettingsModal({
  inbox,
  updateInfo,
  checkingUpdate,
  updating,
  onCheckUpdate,
  onInstallUpdate,
  onRotateCode,
  onClose,
}: SettingsModalProps) {
  return (
    <div className="modal-backdrop">
      <section className="modal settings-modal">
        <button className="modal-close" title="Cerrar configuración" onClick={onClose}>
          <X />
        </button>

        <h2>Configuración y seguridad</h2>
        <p className="muted">NexusDesk · versión {updateInfo?.current_version ?? '0.1.0'}</p>

        <h3>Actualizaciones</h3>
        <p>
          {updateInfo?.available
            ? `Hay una actualización disponible: v${updateInfo.latest_version}.`
            : 'Comprueba manualmente si hay una nueva versión publicada en GitHub.'}
        </p>
        <div className="settings-actions">
          <button disabled={checkingUpdate || updating} onClick={onCheckUpdate}>
            <RefreshCw size={15} />
            {checkingUpdate ? 'Comprobando…' : 'Buscar actualizaciones'}
          </button>
          {updateInfo?.available && updateInfo.download_url && updateInfo.asset_name && (
            <button className="primary" disabled={updating} onClick={onInstallUpdate}>
              <Download size={15} />
              {updating ? 'Descargando…' : `Actualizar a v${updateInfo.latest_version}`}
            </button>
          )}
        </div>

        <h3>Red</h3>
        <p>
          Receptor manual en TCP {HOST_PORT} (y descubrimiento UDP 47991 en la red local).
          Conecta usando la IP LAN/Tailscale o el ID de 9 dígitos dentro de tu misma red Wi-Fi.
          El firewall de Windows debe permitir NexusDesk en la red privada autorizada.
        </p>

        <h3>Seguridad</h3>
        <p>
          Código aleatorio de 128 bits, cifrado Noise y consentimiento por sesión. Acceso
          desatendido y bloqueo de entrada local no disponibles.
        </p>
        <button onClick={onRotateCode}>
          <RefreshCw size={15} />
          Regenerar código de acceso
        </button>

        <h3>Archivos</h3>
        <p>
          Solo se comparte la carpeta Received. Máximo 1 MiB por archivo, sin sobrescrituras.
          El receptor debe conceder permiso.
        </p>
        <code className="path">{inbox}</code>

        <h3>Pantalla</h3>
        <p>
          Monitor principal, captura JPEG optimizada por CPU, hasta 1280 × 720 con canal binario y
          renderizado directo en canvas. La frecuencia real se muestra durante la sesión.
        </p>
        <p className="tiny">Apache-2.0 · Código fuente y estado detallado en README.md</p>
      </section>
    </div>
  );
}
