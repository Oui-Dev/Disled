// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors
/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** Set by the Tauri CLI, so none in a build of the front end alone. */
  readonly TAURI_ENV_PLATFORM?: 'windows' | 'darwin' | 'linux';
}
