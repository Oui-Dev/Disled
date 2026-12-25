// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! Windows: the capture sessions of WASAPI. A session is the use of a
//! capture endpoint by an app, active while its stream runs.

use windows::Win32::Foundation::S_OK;
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2,
    IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::core::{Interface, Result};

pub struct Microphone {
    com: bool,
}

impl Microphone {
    pub fn new() -> Self {
        // SAFETY: COM for this thread only, left in `drop` if it came.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        Self { com }
    }

    /// The first process that captures, 0 when Windows does not tell it. Nothing
    /// is kept in between: a restart of the audio service costs one reading.
    pub fn in_use(&mut self) -> Option<String> {
        endpoints()
            .ok()?
            .iter()
            .find_map(|endpoint| recorder(endpoint).ok()?)
            .map(|pid| pid.to_string())
    }
}

impl Drop for Microphone {
    fn drop(&mut self) {
        if self.com {
            // SAFETY: balances the initialization in `new`.
            unsafe { CoUninitialize() };
        }
    }
}

fn endpoints() -> Result<Vec<IMMDevice>> {
    // SAFETY: COM calls on objects of this thread, whose results the
    // windows crate checks.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let active = devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        Ok((0..active.GetCount()?)
            .filter_map(|index| active.Item(index).ok())
            .collect())
    }
}

/// The process of an active session. The sounds of the system are never a call.
fn recorder(endpoint: &IMMDevice) -> Result<Option<u32>> {
    // SAFETY: COM calls on objects of this thread, whose results the
    // windows crate checks.
    unsafe {
        let manager: IAudioSessionManager2 = endpoint.Activate(CLSCTX_ALL, None)?;
        let sessions = manager.GetSessionEnumerator()?;
        for index in 0..sessions.GetCount()? {
            let Ok(session) = sessions
                .GetSession(index)
                .and_then(|session| session.cast::<IAudioSessionControl2>())
            else {
                continue;
            };
            let active = session
                .GetState()
                .is_ok_and(|state| state == AudioSessionStateActive);
            if active && session.IsSystemSoundsSession() != S_OK {
                return Ok(Some(session.GetProcessId().unwrap_or(0)));
            }
        }
    }
    Ok(None)
}
