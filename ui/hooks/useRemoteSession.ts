import { useCallback, useEffect, useRef, useState } from 'react';
import type React from 'react';
import {
  connectViewer,
  disconnectViewer,
  fetchFrame,
  sendHeartbeat,
  sendRemoteInput,
} from '../api';
import type { Permissions, RemoteInputMessage, SessionStats } from '../types';

const FRAME_INTERVAL_MS = 16;
const HEARTBEAT_INTERVAL_MS = 2000;
const POINTER_THROTTLE_MS = 12;
const MAX_QUEUED_POINTER_MOVES = 2;
const STATS_INTERVAL_MS = 500;

const INITIAL_STATS: SessionStats = {
  fps: 0,
  rateMbps: 0,
  roundtripMs: null,
  width: 0,
  height: 0,
};

interface UseRemoteSessionOptions {
  onError: (message: string) => void;
  onSessionEnded: () => void;
  onConnected: () => Promise<void>;
}

export function useRemoteSession({
  onError,
  onSessionEnded,
  onConnected,
}: UseRemoteSessionOptions) {
  const [permissions, setPermissions] = useState<Permissions>();
  const [remoteAddress, setRemoteAddress] = useState('');
  const [hasFrame, setHasFrame] = useState(false);
  const [stats, setStats] = useState<SessionStats>(INITIAL_STATS);
  const [connecting, setConnecting] = useState(false);
  const [inputEnabled, setInputEnabled] = useState(true);

  const canvasRef = useRef<HTMLCanvasElement>(null);
  const sessionRef = useRef<HTMLDivElement>(null);
  const inputQueueRef = useRef(Promise.resolve());
  const queuedCountRef = useRef(0);
  const lastMoveRef = useRef(0);
  const pressedKeysRef = useRef(new Set<number>());
  const pressedButtonsRef = useRef(new Set<number>());
  const lastPointRef = useRef({ x: 0.5, y: 0.5 });

  useEffect(() => {
    if (!permissions) return;

    let alive = true;
    let frameCount = 0;
    let byteCount = 0;
    let windowStart = performance.now();
    let reportedFirst = false;
    let lastWidth = 0;
    let lastHeight = 0;
    let lastRtt: number | null = null;

    const loop = async () => {
      while (alive) {
        const tick = performance.now();
        try {
          if (permissions.screen) {
            const packet = await fetchFrame();
            if (!alive) return;

            if (packet) {
              const bitmap = await createImageBitmap(packet.blob);
              if (!alive) {
                bitmap.close();
                return;
              }

              const canvas = canvasRef.current;
              if (canvas) {
                if (canvas.width !== packet.width || canvas.height !== packet.height) {
                  canvas.width = packet.width;
                  canvas.height = packet.height;
                }
                const ctx = canvas.getContext('2d', { alpha: false });
                if (ctx) {
                  ctx.imageSmoothingEnabled = true;
                  ctx.imageSmoothingQuality = 'high';
                  ctx.drawImage(bitmap, 0, 0, packet.width, packet.height);
                }
              }
              bitmap.close();

              lastWidth = packet.width;
              lastHeight = packet.height;
              lastRtt = packet.roundtrip_ms;
              byteCount += packet.jpeg_bytes;

              if (!reportedFirst) {
                reportedFirst = true;
                setHasFrame(true);
                setStats({
                  fps: 0,
                  rateMbps: 0,
                  roundtripMs: packet.roundtrip_ms,
                  width: packet.width,
                  height: packet.height,
                });
              }
            }

            frameCount++;
            const elapsed = performance.now() - windowStart;
            if (elapsed >= STATS_INTERVAL_MS && reportedFirst) {
              setStats({
                fps: (frameCount * 1000) / elapsed,
                rateMbps: (byteCount * 8) / elapsed / 1000,
                roundtripMs: lastRtt,
                width: lastWidth,
                height: lastHeight,
              });
              frameCount = 0;
              byteCount = 0;
              windowStart = performance.now();
            }
          } else {
            await sendHeartbeat();
          }
        } catch (err) {
          if (alive) {
            onError(`Sesión finalizada: ${String(err)}`);
            setPermissions(undefined);
            setRemoteAddress('');
            setHasFrame(false);
            setStats(INITIAL_STATS);
            onSessionEnded();
            void disconnectViewer();
          }
          return;
        }

        const interval = permissions.screen ? FRAME_INTERVAL_MS : HEARTBEAT_INTERVAL_MS;
        const delay = Math.max(1, interval - (performance.now() - tick));
        await new Promise((resolve) => setTimeout(resolve, delay));
      }
    };

    void loop();
    return () => {
      alive = false;
    };
  }, [permissions, onError, onSessionEnded]);

  const queueInput = useCallback(
    (message: RemoteInputMessage) => {
      // Serial ordering prevents key-up overtaking key-down.
      queuedCountRef.current++;
      inputQueueRef.current = inputQueueRef.current.then(async () => {
        try {
          await sendRemoteInput(message);
        } catch (err) {
          onError(String(err));
        } finally {
          queuedCountRef.current--;
        }
      });
    },
    [onError],
  );

  const releaseInput = useCallback(() => {
    for (const vk of pressedKeysRef.current) {
      queueInput({ type: 'Key', data: { vk, down: false } });
    }
    pressedKeysRef.current.clear();

    for (const button of pressedButtonsRef.current) {
      queueInput({
        type: 'Pointer',
        data: { ...lastPointRef.current, button, down: false, wheel: 0 },
      });
    }
    pressedButtonsRef.current.clear();
  }, [queueInput]);

  const connect = useCallback(
    async (code: string, address?: string): Promise<boolean> => {
      setConnecting(true);
      onError('');
      try {
        const result = await connectViewer(code, address);
        setPermissions(result.permissions);
        setRemoteAddress(result.address);
        setHasFrame(false);
        setStats(INITIAL_STATS);
        setInputEnabled(true);
        await onConnected();
        return true;
      } catch (err) {
        onError(String(err));
        return false;
      } finally {
        setConnecting(false);
      }
    },
    [onConnected, onError],
  );

  const disconnect = useCallback(async () => {
    releaseInput();
    setPermissions(undefined);
    setRemoteAddress('');
    setHasFrame(false);
    setStats(INITIAL_STATS);
    onSessionEnded();
    await inputQueueRef.current;
    await disconnectViewer();
  }, [onSessionEnded, releaseInput]);

  const handlePointer = useCallback(
    (
      event: React.MouseEvent<HTMLCanvasElement>,
      button: number | null = null,
      down = false,
      wheel = 0,
    ) => {
      if (!permissions?.mouse || !inputEnabled || !canvasRef.current) return;

      const rect = canvasRef.current.getBoundingClientRect();
      if (rect.width === 0 || rect.height === 0) return;

      const x = Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width));
      const y = Math.max(0, Math.min(1, (event.clientY - rect.top) / rect.height));
      lastPointRef.current = { x, y };

      if (button !== null) {
        if (down) pressedButtonsRef.current.add(button);
        else pressedButtonsRef.current.delete(button);
      }

      if (button === null && wheel === 0) {
        if (
          queuedCountRef.current > MAX_QUEUED_POINTER_MOVES ||
          performance.now() - lastMoveRef.current < POINTER_THROTTLE_MS
        ) {
          return;
        }
        lastMoveRef.current = performance.now();
      }

      queueInput({ type: 'Pointer', data: { x, y, button, down, wheel } });
    },
    [inputEnabled, permissions?.mouse, queueInput],
  );

  const handleKey = useCallback(
    (event: React.KeyboardEvent, down: boolean) => {
      if (!permissions?.keyboard || !inputEnabled) return;

      if (event.key === 'Escape') {
        releaseInput();
        setInputEnabled(false);
        return;
      }

      if (event.repeat) return;
      event.preventDefault();

      const vk = event.keyCode;
      if (down) pressedKeysRef.current.add(vk);
      else pressedKeysRef.current.delete(vk);

      queueInput({ type: 'Key', data: { vk, down } });
    },
    [inputEnabled, permissions?.keyboard, queueInput, releaseInput],
  );

  const toggleInput = useCallback(() => {
    releaseInput();
    setInputEnabled((prev) => !prev);
  }, [releaseInput]);

  return {
    permissions,
    remoteAddress,
    hasFrame,
    stats,
    connecting,
    inputEnabled,
    canvasRef,
    sessionRef,
    connect,
    disconnect,
    toggleInput,
    releaseInput,
    handlePointer,
    handleKey,
  };
}
