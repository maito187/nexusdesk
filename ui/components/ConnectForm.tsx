import { useState } from 'react';
import { ArrowRight, KeyRound, Network, ShieldCheck } from 'lucide-react';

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
  const [showManualAddress, setShowManualAddress] = useState(false);

  return (
    <section className="connect-section">
      <h1>Controlar escritorio remoto</h1>
      <p className="muted">
        Introduce el código de un solo uso del otro equipo para conectarte al instante.
      </p>

      <form
        onSubmit={(event) => {
          event.preventDefault();
          onSubmit();
        }}
      >
        <div className="connect-row">
          <div className="address">
            <KeyRound size={20} />
            <input
              aria-label="Código de acceso"
              type="text"
              autoComplete="off"
              spellCheck={false}
              placeholder="Código de un solo uso del equipo remoto"
              value={code}
              onChange={(event) => onCodeChange(event.target.value)}
              required
              minLength={32}
            />
          </div>
          <button className="primary" disabled={disabled}>
            {connecting ? 'Esperando autorización…' : 'Conectar'}
            <ArrowRight size={18} />
          </button>
        </div>

        {(showManualAddress || address.trim().length > 0) && (
          <div className="pair-row">
            <input
              aria-label="IP manual opcional"
              value={address}
              onChange={(event) => onAddressChange(event.target.value)}
              placeholder="Opcional: IP LAN / Tailscale (si no está en el mismo Wi-Fi)"
            />
            <span>
              <Network size={14} /> Directa · LAN / Tailscale
            </span>
          </div>
        )}
      </form>

      <div className="connect-hint">
        <ShieldCheck size={14} />
        <span>
          Conexión cifrada por red local con confirmación de permisos en el equipo remoto.
        </span>
        {!showManualAddress && !address.trim() && (
          <button
            type="button"
            className="link-btn"
            onClick={() => setShowManualAddress(true)}
          >
            Usar IP manual
          </button>
        )}
      </div>
    </section>
  );
}
