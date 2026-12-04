import { useCallback, useEffect, useState } from 'react';
import { fetchStatus } from '../api';
import type { Status } from '../types';

const STATUS_POLL_INTERVAL_MS = 1000;

export function useStatusPolling(onError: (message: string) => void) {
  const [status, setStatus] = useState<Status>();

  const refresh = useCallback(async () => {
    setStatus(await fetchStatus());
  }, []);

  useEffect(() => {
    let mounted = true;

    const poll = async () => {
      try {
        const next = await fetchStatus();
        if (mounted) {
          setStatus(next);
        }
      } catch (err) {
        if (mounted) {
          onError(String(err));
        }
      }
    };

    void poll();
    const timer = setInterval(poll, STATUS_POLL_INTERVAL_MS);

    return () => {
      mounted = false;
      clearInterval(timer);
    };
  }, [onError]);

  return { status, refresh };
}
