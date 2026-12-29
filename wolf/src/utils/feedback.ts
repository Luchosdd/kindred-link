import { signal } from '@preact/signals';
import type { KindredState } from '../net/types';

export type FeedbackEvent =
  | 'matchFound'
  | 'matchAccepted'
  | 'matchDeclined'
  | 'yourPickTurn'
  | 'actionConfirmed'
  | 'invitationReceived';

export const FEEDBACK_STORAGE_KEY = 'kindred.wolf.feedback.v1';

interface FeedbackPrefs {
  sound: boolean;
  haptic: boolean;
}

function loadPrefs(): FeedbackPrefs {
  if (typeof localStorage === 'undefined') {
    return { sound: true, haptic: true };
  }
  try {
    const raw = localStorage.getItem(FEEDBACK_STORAGE_KEY);
    if (!raw) return { sound: true, haptic: true };
    const parsed = JSON.parse(raw) as Partial<FeedbackPrefs>;
    return {
      sound: parsed.sound !== false,
      haptic: parsed.haptic !== false,
    };
  } catch {
    return { sound: true, haptic: true };
  }
}

function savePrefs(prefs: FeedbackPrefs): void {
  if (typeof localStorage === 'undefined') return;
  try {
    localStorage.setItem(FEEDBACK_STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // Ignorar errores de cuota o modo privado.
  }
}

const initialPrefs = loadPrefs();
export const soundEnabled = signal<boolean>(initialPrefs.sound);
export const hapticEnabled = signal<boolean>(initialPrefs.haptic);

export function setSoundEnabled(value: boolean): void {
  soundEnabled.value = value;
  savePrefs({ sound: value, haptic: hapticEnabled.value });
}

export function setHapticEnabled(value: boolean): void {
  hapticEnabled.value = value;
  savePrefs({ sound: soundEnabled.value, haptic: value });
}

/**
 * Detector puro de flancos: dispara feedback ÚNICAMENTE para los eventos solicitados:
 * 1. Partida encontrada (`matchFound`)
 * 2. Partida aceptada (`matchAccepted`)
 * 3. Partida rechazada (`matchDeclined`)
 * 4. Turno propio de pick (`yourPickTurn`)
 * 5. Confirmación háptica breve al fijar pick/ban propio (`actionConfirmed`)
 */
export function detectFeedbackEvents(
  prev: KindredState | null,
  next: KindredState,
  notifiedPickActions: Set<number>,
): FeedbackEvent[] {
  if (!prev) {
    return [];
  }

  const events: FeedbackEvent[] = [];

  const prevRcActive =
    prev.phase === 'ReadyCheck' &&
    (!prev.readyCheck || prev.readyCheck.state.toLowerCase() === 'inprogress');
  const nextRcActive =
    next.phase === 'ReadyCheck' &&
    (!next.readyCheck || next.readyCheck.state.toLowerCase() === 'inprogress');
  const prevResp = prev.readyCheck?.playerResponse ?? 'None';
  const nextResp = next.readyCheck?.playerResponse ?? 'None';

  if (nextRcActive && !prevRcActive && nextResp === 'None') {
    events.push('matchFound');
  }

  if (next.phase === 'ReadyCheck' && prevResp !== 'Accepted' && nextResp === 'Accepted') {
    events.push('matchAccepted');
  }

  if (next.phase === 'ReadyCheck' && prevResp !== 'Declined' && nextResp === 'Declined') {
    events.push('matchDeclined');
  }

  const prevInviteIds = new Set(prev.receivedInvitations.map((i) => i.invitationId));
  if (next.receivedInvitations.some((i) => !prevInviteIds.has(i.invitationId))) {
    events.push('invitationReceived');
  }

  if (next.phase !== 'ChampSelect') {
    notifiedPickActions.clear();
  } else if (next.champSelect) {
    const cs = next.champSelect;
    let confirmedOwnAction = false;
    for (const action of cs.actions) {
      if (
        action.actorCellId === cs.localCellId &&
        action.actionType === 'pick' &&
        action.isInProgress &&
        !action.completed &&
        !notifiedPickActions.has(action.id)
      ) {
        notifiedPickActions.add(action.id);
        events.push('yourPickTurn');
      }

      if (
        !confirmedOwnAction &&
        prev.champSelect &&
        action.actorCellId === cs.localCellId &&
        (action.actionType === 'pick' || action.actionType === 'ban') &&
        action.completed
      ) {
        const prevAction = prev.champSelect.actions.find((a) => a.id === action.id);
        if (prevAction && !prevAction.completed) {
          confirmedOwnAction = true;
          events.push('actionConfirmed');
        }
      }
    }
  }

  return events;
}

const HAPTIC_PATTERNS: Record<FeedbackEvent, number | number[]> = {
  matchFound: [140, 80, 140, 80, 260],
  matchAccepted: [45, 40, 75],
  matchDeclined: [90],
  yourPickTurn: [110, 70, 180],
  actionConfirmed: 30,
  invitationReceived: [40, 60, 40],
};

let sharedAudioCtx: AudioContext | null = null;

function getAudioContext(): AudioContext | null {
  if (typeof window === 'undefined') return null;
  const Ctor =
    window.AudioContext ??
    (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
  if (!Ctor) return null;
  if (!sharedAudioCtx) {
    sharedAudioCtx = new Ctor();
  }
  if (sharedAudioCtx.state === 'suspended') {
    void sharedAudioCtx.resume().catch(() => {});
  }
  return sharedAudioCtx;
}

/**
 * Desbloquea el contexto de audio móvil tras el primer toque del usuario.
 */
export function installAudioUnlock(): () => void {
  if (typeof window === 'undefined') return () => {};
  const unlock = () => {
    getAudioContext();
  };
  window.addEventListener('pointerdown', unlock, { once: true, passive: true });
  window.addEventListener('touchstart', unlock, { once: true, passive: true });
  return () => {
    window.removeEventListener('pointerdown', unlock);
    window.removeEventListener('touchstart', unlock);
  };
}

function playTone(
  ctx: AudioContext,
  freq: number,
  startOffset: number,
  duration: number,
  type: OscillatorType,
  peakGain: number,
  freqEnd?: number,
): void {
  const now = ctx.currentTime + startOffset;
  const osc = ctx.createOscillator();
  const filter = ctx.createBiquadFilter();
  const gain = ctx.createGain();

  osc.type = type;
  osc.frequency.setValueAtTime(freq, now);
  if (freqEnd !== undefined) {
    osc.frequency.exponentialRampToValueAtTime(freqEnd, now + duration);
  }

  filter.type = 'lowpass';
  filter.frequency.setValueAtTime(2200, now);

  gain.gain.setValueAtTime(0.0001, now);
  gain.gain.exponentialRampToValueAtTime(peakGain, now + 0.025);
  gain.gain.exponentialRampToValueAtTime(0.0001, now + duration);

  osc.connect(filter);
  filter.connect(gain);
  gain.connect(ctx.destination);

  osc.start(now);
  osc.stop(now + duration + 0.03);
}

export function triggerFeedback(event: FeedbackEvent): void {
  if (hapticEnabled.value && typeof navigator !== 'undefined' && typeof navigator.vibrate === 'function') {
    try {
      navigator.vibrate(HAPTIC_PATTERNS[event]);
    } catch {
      // Ignorar si el navegador bloquea la vibración.
    }
  }

  if (!soundEnabled.value || event === 'actionConfirmed') {
    return;
  }

  const ctx = getAudioContext();
  if (!ctx) return;

  try {
    switch (event) {
      case 'matchFound':
        // Campanada ceremoniosa grave + quinta ascendente
        playTone(ctx, 196.0, 0.0, 0.85, 'triangle', 0.22, 192.0);
        playTone(ctx, 293.66, 0.06, 0.72, 'sine', 0.16);
        playTone(ctx, 392.0, 0.18, 0.65, 'sine', 0.14);
        break;
      case 'matchAccepted':
        // Dos notas ascendentes claras de confirmación
        playTone(ctx, 523.25, 0.0, 0.18, 'sine', 0.14);
        playTone(ctx, 783.99, 0.11, 0.34, 'sine', 0.16);
        break;
      case 'matchDeclined':
        // Tono suave descendente
        playTone(ctx, 329.63, 0.0, 0.18, 'triangle', 0.13);
        playTone(ctx, 246.94, 0.12, 0.28, 'triangle', 0.11);
        break;
      case 'yourPickTurn':
        // Tríada luminosa de turno de elección
        playTone(ctx, 587.33, 0.0, 0.28, 'sine', 0.15);
        playTone(ctx, 739.99, 0.12, 0.3, 'sine', 0.14);
        playTone(ctx, 880.0, 0.24, 0.45, 'triangle', 0.12);
        break;
      case 'invitationReceived':
        // Campanada suave de dos notas al recibir invitación
        playTone(ctx, 659.25, 0.0, 0.16, 'sine', 0.11);
        playTone(ctx, 987.77, 0.1, 0.24, 'sine', 0.1);
        break;
    }
  } catch {
    // Ignorar errores de contexto de audio cerrado.
  }
}
