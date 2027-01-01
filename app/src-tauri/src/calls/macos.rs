// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! macOS: the process objects of CoreAudio, from macOS 14.2, read every
//! second. Each tells whether its process runs an input, and from which
//! devices. Only properties are read: no stream, no tap, no IOProc, and no
//! AVFoundation, so macOS has nothing to ask the user, and the bundle
//! declares no use of the microphone (`NSMicrophoneUsageDescription`), which
//! the CI checks.

use std::ptr::{self, NonNull};

use objc2::rc::Retained;
use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID,
    AudioObjectPropertyAddress, AudioObjectPropertyScope, AudioObjectPropertySelector,
    kAudioDevicePropertyStreams, kAudioHardwarePropertyProcessObjectList,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal as GLOBAL,
    kAudioObjectPropertyScopeInput as INPUT, kAudioObjectSystemObject,
    kAudioProcessPropertyBundleID, kAudioProcessPropertyDevices,
    kAudioProcessPropertyIsRunningInput, kAudioProcessPropertyIsRunningOutput,
    kAudioProcessPropertyPID,
};
use objc2_foundation::NSString;

pub struct Microphone;

impl Microphone {
    pub fn new() -> Self {
        Self
    }

    /// The first process that records a microphone: its number, 0 when
    /// CoreAudio does not tell it, and the bundle identifier of its app.
    pub fn in_use(&mut self) -> Option<String> {
        let system = kAudioObjectSystemObject as AudioObjectID;
        let process =
            read::<AudioObjectID>(system, kAudioHardwarePropertyProcessObjectList, GLOBAL)
                .into_iter()
                .find(|&process| records(process))?;
        let pid = read::<i32>(process, kAudioProcessPropertyPID, GLOBAL)
            .first()
            .copied()
            .unwrap_or(0);
        Some(match bundle(process) {
            Some(bundle) => format!("{pid} ({bundle})"),
            None => pid.to_string(),
        })
    }
}

/// A process that only listens to what the Mac plays, as Now Playing and Siri
/// do, runs an input too, but none of its devices is a microphone. In a call,
/// CoreAudio sometimes names the speakers alone: a call plays as well.
fn records(process: AudioObjectID) -> bool {
    let runs = |selector| {
        read::<u32>(process, selector, GLOBAL)
            .first()
            .is_some_and(|&running| running != 0)
    };
    let microphone = |&device: &AudioObjectID| {
        !read::<AudioObjectID>(device, kAudioDevicePropertyStreams, INPUT).is_empty()
    };
    // First, since most processes have none and the flags cost more to read.
    let devices = read::<AudioObjectID>(process, kAudioProcessPropertyDevices, INPUT);
    !devices.is_empty()
        && runs(kAudioProcessPropertyIsRunningInput)
        && (devices.iter().any(microphone) || runs(kAudioProcessPropertyIsRunningOutput))
}

fn bundle(process: AudioObjectID) -> Option<Retained<NSString>> {
    let bundle = *read::<Option<NonNull<NSString>>>(process, kAudioProcessPropertyBundleID, GLOBAL)
        .first()?;
    // SAFETY: a CFString, which is an NSString too, and which CoreAudio
    // leaves to the caller to release.
    unsafe { Retained::from_raw(bundle?.as_ptr()) }.filter(|bundle| !bundle.is_empty())
}

/// `T` is the type that CoreAudio documents for the property.
fn read<T: Copy + Default>(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> Vec<T> {
    let address = AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    };
    let address = NonNull::from(&address);
    let mut size = 0;
    // SAFETY: a valid address, and a size to write.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(object, address, 0, ptr::null(), NonNull::from(&mut size))
    };
    if status != 0 || size == 0 {
        return Vec::new();
    }
    let mut values = vec![T::default(); size as usize / size_of::<T>()];
    size = size_of_val(values.as_slice()) as u32;
    // SAFETY: `values` holds `size` bytes, and CoreAudio writes no more.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            address,
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(values.as_mut_slice()).cast(),
        )
    };
    if status != 0 {
        return Vec::new();
    }
    // The list may have shrunk since its size was read.
    values.truncate(size as usize / size_of::<T>());
    values
}
