import { useEffect, useState } from 'react';
import { ShieldCheck } from 'lucide-react';
import {
  INITIAL_PERMISSIONS,
  PERMISSION_LABELS,
  type PendingRequest,
  type Permissions,
} from '../types';

interface ConsentModalProps {
  pending: PendingRequest;
  onDecision: (permissions: Permissions | null) => void;
}

export function ConsentModal({ pending, onDecision }: ConsentModalProps) {
  const [grant, setGrant] = useState<Permissions>(INITIAL_PERMISSIONS);

  useEffect(() => {
    setGrant(INITIAL_PERMISSIONS);
  }, [pending.peer]);

  return (
    <div className="modal-backdrop">
      <section className="modal">
        <div className="modal-icon">
          <ShieldCheck size={28} />
        </div>
        <h2>Solicitud de acceso remoto</h2>
        <p>
          <b>{pending.name}</b> solicita conectarse desde {pending.peer}.
        </p>
        <p className="muted">
          Confirma la identidad del operador por otro medio. Autoriza solo lo necesario.
        </p>

        <div className="permission-options">
          {(Object.entries(PERMISSION_LABELS) as [keyof Permissions, string][]).map(
            ([key, label]) => (
              <label key={key}>
                <input
                  type="checkbox"
                  checked={grant[key]}
                  onChange={(event) =>
                    setGrant({ ...grant, [key]: event.target.checked })
                  }
                />
                {label}
              </label>
            ),
          )}
        </div>

        <p className="tiny">
          Puedes finalizar la sesión en cualquier momento. La solicitud caduca en 60 segundos.
        </p>

        <div className="modal-actions">
          <button onClick={() => onDecision(null)}>Rechazar</button>
          <button className="primary" onClick={() => onDecision(grant)}>
            Autorizar sesión
          </button>
        </div>
      </section>
    </div>
  );
}
