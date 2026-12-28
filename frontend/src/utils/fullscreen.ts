import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { api, isTauri } from '../api/bridge';
import type { WindowFullscreenReport } from '../api/types';

export async function enterFullscreen(): Promise<WindowFullscreenReport> {
  if (isTauri()) {
    try {
      return await api.setImmersiveFullscreen(true);
    } catch (e) {
      return {
        is_fullscreen: false,
        immersive_active: true,
        fallback_borderless: true,
        supported: false,
        message: String(e),
      };
    }
  }

  // Browser / preview fallback using standard Fullscreen API when permitted by user gesture
  try {
    if (!document.fullscreenElement && document.documentElement.requestFullscreen) {
      await document.documentElement.requestFullscreen();
      return {
        is_fullscreen: true,
        immersive_active: true,
        fallback_borderless: false,
        supported: true,
        message: null,
      };
    }
  } catch {
    // Graceful viewport fallback when headless/browser blocks requestFullscreen
  }
  return {
    is_fullscreen: Boolean(document.fullscreenElement),
    immersive_active: true,
    fallback_borderless: !document.fullscreenElement,
    supported: Boolean(document.fullscreenElement),
    message: null,
  };
}

export async function exitFullscreen(): Promise<WindowFullscreenReport> {
  if (isTauri()) {
    try {
      return await api.setImmersiveFullscreen(false);
    } catch (e) {
      return {
        is_fullscreen: false,
        immersive_active: false,
        fallback_borderless: false,
        supported: false,
        message: String(e),
      };
    }
  }

  try {
    if (document.fullscreenElement && document.exitFullscreen) {
      await document.exitFullscreen();
    }
  } catch {
    // Ignore browser exit errors
  }
  return {
    is_fullscreen: false,
    immersive_active: false,
    fallback_borderless: false,
    supported: true,
    message: null,
  };
}

export function subscribeFullscreenChanges(
  onChange: (isFullscreen: boolean) => void,
): () => void {
  if (isTauri()) {
    let active = true;
    let unlisten: UnlistenFn | null = null;
    listen<{ is_fullscreen: boolean }>('nexshell://fullscreen-changed', (event) => {
      if (active) onChange(Boolean(event.payload?.is_fullscreen));
    })
      .then((fn) => {
        if (!active) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {
        // Ignore if event bridge unavailable
      });
    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }

  const handler = () => {
    onChange(Boolean(document.fullscreenElement));
  };
  document.addEventListener('fullscreenchange', handler);
  return () => {
    document.removeEventListener('fullscreenchange', handler);
  };
}
