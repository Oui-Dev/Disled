// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

// Live telemetry of the page Lamp: the stream period, the last
// samples for the charts, and CSV recordings.

import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { save } from '@tauri-apps/plugin-dialog';
import { formatDate, useThrottleFn } from '@vueuse/core';
import { defineStore } from 'pinia';
import { computed, ref, shallowRef, watch } from 'vue';
import type { Telemetry } from '@/bindings/Telemetry';
import { deviceSend, saveCsv } from '@/ipc/commands';
import { on } from '@/ipc/events';
import { csvFile, telemetryRow } from '@/utils/csv';
import { useErrorStore } from './errors';
import { useLampStore } from './lamp';

/** Samples kept for the charts: 30 s at 50 ms, 10 min at 1 s. */
const HISTORY_LENGTH = 600;
/** The stream period when the window opens, in ms, at which the charts hold the last 2.5 min. */
const DEFAULT_PERIOD_MS = 250;
/** How often the charts are drawn at most, ms. */
const DRAW_MS = 100;

export type Sample = Telemetry & { uptime: string };

/**
 * The lamp's uptime as h:mm:ss.mmm, the x value of the charts. Each sample
 * gets its own, since the chart merges the samples of a same value.
 */
function formatUptime(ms: number): string {
  const seconds = Math.floor(ms / 1000) % 60;
  const minutes = Math.floor(ms / 60_000) % 60;
  const hours = Math.floor(ms / 3_600_000);
  const pad = (value: number, digits = 2) => String(value).padStart(digits, '0');
  return `${hours}:${pad(minutes)}:${pad(seconds)}.${pad(ms % 1000, 3)}`;
}

export const useTelemetryStore = defineStore('telemetry', () => {
  const errors = useErrorStore();
  const lamp = useLampStore();

  /** 0 stops the stream. */
  const periodMs = ref(DEFAULT_PERIOD_MS);
  const latest = ref<Telemetry | null>(null);
  /** The last samples, oldest first. */
  let samples: Sample[] = [];
  /** The same, as the charts draw them. Deep reactivity would cost too much at this rate. */
  const history = shallowRef<Sample[]>([]);
  const recording = ref(false);
  const recordedRows = ref(0);
  let rows: string[] = [];

  /** Set by the page that shows the charts. */
  const shown = ref(false);
  const active = computed(() => (shown.value || recording.value) && lamp.state !== null);

  /** The period the user picked. */
  async function setPeriod(ms: number): Promise<void> {
    periodMs.value = ms;
    await lamp.send({ kind: 'set_telemetry', period_ms: ms });
  }

  /** WebView2 does not hide the page of a minimized window, whose size is then 0. */
  let minimized = false;
  void getCurrentWebviewWindow().onResized(({ payload: { width } }) => {
    minimized = width === 0;
  });
  const draw = useThrottleFn(
    () => {
      if (!document.hidden && !minimized) {
        history.value = samples;
      }
    },
    DRAW_MS,
    true,
  );

  function receive(sample: Telemetry): void {
    latest.value = sample;
    samples = [
      ...samples.slice(1 - HISTORY_LENGTH),
      { ...sample, uptime: formatUptime(sample.uptime_ms) },
    ];
    void draw();
    if (recording.value) {
      rows.push(telemetryRow(sample, lamp.state));
      recordedRows.value = rows.length;
    }
  }

  const listening = on('device-message', ({ message }) => {
    if (message.kind === 'telemetry' && active.value) {
      receive(message);
    }
  });

  // A lamp that comes back streams nothing until asked, and counts its uptime from zero.
  watch(active, async (now) => {
    if (!now) {
      latest.value = null;
      samples = [];
      history.value = [];
    }
    // Once the samples have a listener.
    await listening;
    await deviceSend({ kind: 'set_telemetry', period_ms: active.value ? periodMs.value : 0 });
  });

  function startRecording(): void {
    rows = [];
    recordedRows.value = 0;
    recording.value = true;
  }

  function stopRecording(): void {
    recording.value = false;
  }

  /** Asks where to save the recording, with a dialog of this title, named after the local time. */
  async function exportRecording(dialogTitle: string): Promise<void> {
    const path = await save({
      title: dialogTitle,
      defaultPath: `disled-${formatDate(new Date(), 'YYYY-MM-DD-HH-mm-ss')}.csv`,
      filters: [{ name: 'CSV', extensions: ['csv'] }],
    });
    if (path === null) {
      return;
    }
    await errors.attempt(saveCsv(path, csvFile(rows)));
  }

  return {
    periodMs,
    shown,
    latest,
    history,
    recording,
    recordedRows,
    setPeriod,
    startRecording,
    stopRecording,
    exportRecording,
  };
});
