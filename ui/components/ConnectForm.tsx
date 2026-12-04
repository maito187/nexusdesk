import { ArrowRight, Monitor, Network, ShieldCheck } from 'lucide-react';

interface ConnectFormProps {
  address: string;
  code: string;
  connecting: boolean;
  disabled: boolean;
  onAddressChange: (value: string) => void;
  onCodeChange: (value: string) => void;
  onSubmit: () => void;
}

export function ConnectForm({
  address,
  code,
  connecting,
  disabled,
  onAddressChange,
  onCodeChange,
  onSubmit,
}: ConnectFormProps) {
  return (
    <section className="connect-section">
      <h1>Controlar escritorio remoto</h1>
      <p className="muted">Conecta con otro equipo y trabaja como si estuvieras allí.</p>

      <form
        onSubmit={(event) => {
          event.preventDefault();
          onSubmit();
        }}
      >
        <div className="connect-row">
          <div className="address">
            <Monitor size={20} />
            <input
              aria-label="IP o ID remoto"
              value={address}
              onChange={(event) => onAddressChange(event.target.value)}
              placeholder="IP LAN / Tailscale o ID de 9 dígitos (misma red)"
              required
            />
          </div>
          <button className="primary" disabled={disabled}>
            {connecting ? 'Esperando autorización…' : 'Conectar'}
            <ArrowRight size={18} />
          </button>
        </div>

        <div className="pair-row">
          <input
            aria-label="Código de acceso"
            type="password"
            autoComplete="off"
            placeholder="Código de un solo uso del receptor"
            value={code}
            onChange={(event) => onCodeChange(event.target.value)}
            required
            minLength={32}
          />
          <span>
            <Network size={14} /> Directa · LAN / Tailscale
          </span>
        </div>
      </form>

      <div className="connect-hint">
        <ShieldCheck size={14} /> Conexión cifrada por IP directa o por ID de 9 dígitos dentro de tu red local.
      </div>
    </section>
  );
}
