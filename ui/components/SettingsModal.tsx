import { RefreshCw, X } from 'lucide-react';
import { HOST_PORT } from '../types';

interface SettingsModalProps {
  inbox?: string;
  version: string;
  onRotateCode: () => void;
  onClose: () => void;
}

export function SettingsModal({
  inbox,
  version,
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
        <p className="muted">NexusDesk · versión {version}</p>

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
          Monitor principal, captura rápida Win32 GDI sin cambios redundantes, hasta 1920 × 1080
          con canal binario y renderizado directo en canvas.
        </p>
        <p className="tiny">Apache-2.0 · Código fuente y estado detallado en README.md</p>
      </section>
    </div>
  );
}
