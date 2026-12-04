import { useState } from 'react';
import { LayoutGrid, List, Monitor, MoreHorizontal, Search, Star } from 'lucide-react';
import type { DeviceUpdatePatch } from '../api';
import type { Device, DeviceTab } from '../types';

const TABS: DeviceTab[] = ['Recientes', 'Favoritos', 'Todos los dispositivos'];

interface DeviceListProps {
  devices: Device[];
  onSelectAddress: (address: string) => void;
  onUpdateDevice: (device: Device, patch: DeviceUpdatePatch) => void;
}

export function DeviceList({ devices, onSelectAddress, onUpdateDevice }: DeviceListProps) {
  const [tab, setTab] = useState<DeviceTab>('Recientes');
  const [query, setQuery] = useState('');
  const [listView, setListView] = useState(false);
  const [openMenuAddress, setOpenMenuAddress] = useState<string>();

  const filteredDevices = devices.filter(
    (device) =>
      (tab !== 'Favoritos' || device.favorite) &&
      `${device.name} ${device.address}`.toLowerCase().includes(query.toLowerCase()),
  );

  return (
    <section className="devices">
      <div className="tabs">
        {TABS.map((item) => (
          <button
            key={item}
            className={item === tab ? 'selected' : ''}
            onClick={() => setTab(item)}
          >
            {item}
            {item === 'Recientes' && <span>{devices.length}</span>}
          </button>
        ))}
      </div>

      <div className="device-heading">
        <h3>
          {tab === 'Favoritos' ? 'Tus favoritos' : 'Tus equipos'}
          <span>{filteredDevices.length} dispositivos</span>
        </h3>

        <div className="view-tools">
          <div className="search">
            <Search size={16} />
            <input
              aria-label="Buscar dispositivos"
              placeholder="Buscar equipo"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
            />
          </div>
          <button
            title="Vista de cuadrícula"
            className={!listView ? 'selected' : ''}
            onClick={() => setListView(false)}
          >
            <LayoutGrid size={17} />
          </button>
          <button
            title="Vista de lista"
            className={listView ? 'selected' : ''}
            onClick={() => setListView(true)}
          >
            <List size={18} />
          </button>
        </div>
      </div>

      {filteredDevices.length === 0 ? (
        <div className="empty">
          <div className="empty-icon">
            <Monitor size={34} />
          </div>
          <h3>{query ? 'No se encontraron equipos' : 'Tu próxima conexión empieza aquí'}</h3>
          <p>
            {query
              ? 'Prueba con otro nombre o dirección IP.'
              : 'Los equipos aparecerán después de una conexión autorizada.'}
          </p>
          <div>
            <span>1</span> Abre NexusDesk <i>→</i>
            <span>2</span> Comparte IP o ID y código <i>→</i>
            <span>3</span> Autoriza el acceso
          </div>
        </div>
      ) : (
        <div className={listView ? 'device-list' : 'device-grid'}>
          {filteredDevices.map((device, index) => (
            <article
              className="device-card"
              key={device.address}
              onDoubleClick={() => onSelectAddress(device.address)}
            >
              <div className={`device-art color-${index % 4}`}>
                <Monitor size={44} />
                <span>WINDOWS</span>
              </div>

              <div className="device-info">
                <h3>{device.name}</h3>
                <p>{device.address}</p>
                <small>Última conexión · {device.last_seen} UTC</small>
                <div className="device-state">
                  <span className="dot" />
                  Disponibilidad sin comprobar
                </div>
              </div>

              <div className="card-actions">
                <button
                  title={device.favorite ? 'Quitar de favoritos' : 'Añadir a favoritos'}
                  onClick={() => onUpdateDevice(device, { favorite: !device.favorite })}
                >
                  <Star
                    size={16}
                    fill={device.favorite ? '#e1b16b' : 'none'}
                    color={device.favorite ? '#e1b16b' : 'currentColor'}
                  />
                </button>
                <button
                  title="Opciones del equipo"
                  onClick={() =>
                    setOpenMenuAddress(
                      openMenuAddress === device.address ? undefined : device.address,
                    )
                  }
                >
                  <MoreHorizontal size={18} />
                </button>
              </div>

              {openMenuAddress === device.address && (
                <div className="card-menu">
                  <button
                    onClick={() => {
                      const nextName = prompt('Nombre del equipo', device.name);
                      if (nextName) {
                        onUpdateDevice(device, { name: nextName });
                      }
                      setOpenMenuAddress(undefined);
                    }}
                  >
                    Cambiar nombre
                  </button>
                  <button
                    onClick={() => {
                      onUpdateDevice(device, { delete: true });
                      setOpenMenuAddress(undefined);
                    }}
                  >
                    Eliminar del historial
                  </button>
                </div>
              )}
            </article>
          ))}
        </div>
      )}
    </section>
  );
}
