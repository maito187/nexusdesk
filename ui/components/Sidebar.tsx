import { Copy, Monitor, RefreshCw, Settings, ShieldCheck } from 'lucide-react';
import type { Status } from '../types';

interface SidebarProps {
  status?: Status;
  onCopy: (value: string) => void;
  onRotateCode: () => void;
  onOpenSettings: () => void;
}

export function Sidebar({ status, onCopy, onRotateCode, onOpenSettings }: SidebarProps) {
  const formattedId = status?.id.replace(/(\d{3})(?=\d)/g, '$1 ') ?? '—';
  const formattedCode = status?.code.match(/.{1,4}/g)?.join(' ') ?? '—';

  return (
    <aside>
      <div className="brand">
        <div className="brand-mark">
          <Monitor size={23} />
        </div>
        <strong>
          Nexus<span>Desk</span>
        </strong>
      </div>

      <div className="local-label">ESTE EQUIPO</div>
      <h2>Tu escritorio</h2>
      <p className="muted">
        Comparte acceso.
        <br />
        Mantén el control.
      </p>

      <label className="field-label">Identificador local</label>
      <div className="id-row">
        <b>{formattedId}</b>
        <button title="Copiar ID" onClick={() => onCopy(status?.id ?? '')}>
          <Copy size={15} />
        </button>
      </div>
      <p className="tiny">El MVP conecta mediante IP. Este ID aún no tiene resolución global.</p>

      <label className="field-label">Código de un solo uso</label>
      <div className="code">
        <code>{formattedCode}</code>
        <div>
          <button title="Copiar código" onClick={() => onCopy(status?.code ?? '')}>
            <Copy size={15} />
          </button>
          <button title="Regenerar código" onClick={onRotateCode}>
            <RefreshCw size={15} />
          </button>
        </div>
      </div>

      <div className="host-state">
        <span className={`dot ${status?.listening ? 'green' : ''}`} />
        {status?.listening ? 'Receptor habilitado' : 'Receptor desactivado'}
      </div>

      <div className="security-note">
        <ShieldCheck size={19} />
        <div>
          <b>Tú autorizas cada sesión</b>
          <p>Los permisos se conceden en este equipo.</p>
        </div>
      </div>

      <div className="aside-bottom">
        <button className="nav-button" onClick={onOpenSettings}>
          <Settings size={18} />
          Configuración
        </button>
        <span className="tiny">Código abierto · Sin suscripciones</span>
      </div>
    </aside>
  );
}
