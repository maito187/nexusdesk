import { useCallback, useEffect, useRef, useState } from 'react';
import type React from 'react';
import {
  connectViewer,
  disconnectViewer,
  fetchFrame,
  sendHeartbeat,
  sendRemoteInput,
} from '../api';
import type { Frame, Permissions, RemoteInputMessage } from '../types';

const FRAME_INTERVAL_MS = 120;
const HEARTBEAT_INTERVAL_MS = 2000;
const POINTER_THROTTLE_MS = 45;
const MAX_QUEUED_POINTER_MOVES = 2;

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
  const [frame, setFrame] = useState<Frame>();
  const [fps, setFps] = useState(0);
  const [rate, setRate] = useState(0);
  const [connecting, setConnecting] = useState(false);
  const [inputEnabled, setInputEnabled] = useState(true);

  const screenRef = useRef<HTMLImageElement>(null);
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

    const loop = async () => {
      while (alive) {
        const tick = performance.now();
        try {
          if (permissions.screen) {
            const nextFrame = await fetchFrame();
            if (!alive) return;

            setFrame(nextFrame);
            frameCount++;
            byteCount += nextFrame.jpeg_bytes;

            const elapsed = performance.now() - windowStart;
            if (elapsed >= 1000) {
              setFps((frameCount * 1000) / elapsed);
              setRate((byteCount * 8) / elapsed / 1000);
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
            setFrame(undefined);
            onSessionEnded();
            void disconnectViewer();
          }
          return;
        }

        const interval = permissions.screen ? FRAME_INTERVAL_MS : HEARTBEAT_INTERVAL_MS;
        const delay = Math.max(10, interval - (performance.now() - tick));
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
    async (address: string, code: string): Promise<boolean> => {
      setConnecting(true);
      onError('');
      try {
        const granted = await connectViewer(address, code);
        setPermissions(granted);
        setFps(0);
        setRate(0);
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
    setFrame(undefined);
    onSessionEnded();
    await inputQueueRef.current;
    await disconnectViewer();
  }, [onSessionEnded, releaseInput]);

  const handlePointer = useCallback(
    (
      event: React.MouseEvent<HTMLImageElement>,
      button: number | null = null,
      down = false,
      wheel = 0,
    ) => {
      if (!permissions?.mouse || !inputEnabled || !screenRef.current) return;

      const rect = screenRef.current.getBoundingClientRect();
      // The image element itself matches the rendered bitmap without letterbox padding.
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
    frame,
    fps,
    rate,
    connecting,
    inputEnabled,
    screenRef,
    sessionRef,
    connect,
    disconnect,
    toggleInput,
    releaseInput,
    handlePointer,
    handleKey,
  };
}
