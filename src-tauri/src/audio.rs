//! The microphones Windows knows and the mute switch of the chosen one. One thread owns all of it: it
//! takes orders, and looks every second for what others changed.

use serde::{Deserialize, Serialize};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ,
};
use windows::core::Result;

const LOOK_EVERY: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
}

/// The microphone the user chose. Version 1 kept only the name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub id: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Mic {
    pub devices: Vec<Device>,
    /// The one being switched: the chosen one, or Windows' default while that is unplugged.
    pub current: Option<Device>,
    pub muted: bool,
}

pub enum Order {
    Toggle,
    Choose(Choice),
}

pub struct Audio(Sender<Order>);

impl Audio {
    pub fn send(&self, order: Order) {
        let _ = self.0.send(order);
    }
}

/// The chosen device by id, then by name (a device gets a new id in another USB port), then Windows'
/// default, then any.
fn pick<'a>(devices: &'a [Device], default: Option<&str>, choice: &Choice) -> Option<&'a Device> {
    let by = |test: &dyn Fn(&Device) -> bool| devices.iter().find(|device| test(device));
    by(&|device| Some(&device.id) == choice.id.as_ref())
        .or_else(|| by(&|device| Some(&device.name) == choice.name.as_ref()))
        .or_else(|| by(&|device| Some(device.id.as_str()) == default))
        .or_else(|| devices.first())
}

fn id(device: &IMMDevice) -> Result<String> {
    // SAFETY: GetId hands over a string that ends in zero and that we free once, after copying it.
    unsafe {
        let text = device.GetId()?;
        let copy = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0.cast()));
        Ok(copy)
    }
}

struct Windows {
    enumerator: IMMDeviceEnumerator,
}

impl Windows {
    /// Call on the thread that will use it; COM is set up for that thread.
    fn new() -> Result<Self> {
        // SAFETY: plain COM setup; the interfaces stay on this thread.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let enumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            Ok(Self { enumerator })
        }
    }

    fn devices(&self) -> Result<Vec<Device>> {
        // SAFETY: calls on live interfaces of this thread.
        unsafe {
            let list = self
                .enumerator
                .EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            let mut devices = Vec::new();
            for index in 0..list.GetCount()? {
                // One that is pulled out meanwhile is left out.
                let found = list.Item(index).and_then(|device| {
                    let store = device.OpenPropertyStore(STGM_READ)?;
                    let name = store.GetValue(&PKEY_Device_FriendlyName)?.to_string();
                    Ok(Device {
                        id: id(&device)?,
                        name,
                    })
                });
                devices.extend(found);
            }
            Ok(devices)
        }
    }

    fn default(&self) -> Option<String> {
        // SAFETY: as above.
        unsafe { self.enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) }
            .and_then(|device| id(&device))
            .ok()
    }

    fn volume(&self, device: &Device) -> Result<IAudioEndpointVolume> {
        let id = windows::core::HSTRING::from(&device.id);
        // SAFETY: as above.
        unsafe { self.enumerator.GetDevice(&id)?.Activate(CLSCTX_ALL, None) }
    }

    fn look(&self, choice: &Choice) -> Result<Mic> {
        let devices = self.devices()?;
        let default = self.default();
        let Some(current) = pick(&devices, default.as_deref(), choice).cloned() else {
            return Ok(Mic::default());
        };
        // SAFETY: as above.
        let muted = unsafe { self.volume(&current)?.GetMute()? }.as_bool();
        Ok(Mic {
            devices,
            current: Some(current),
            muted,
        })
    }

    fn set_muted(&self, device: &Device, muted: bool) -> Result<()> {
        // SAFETY: as above; no event context is passed.
        unsafe { self.volume(device)?.SetMute(muted, std::ptr::null()) }
    }
}

/// Starts the thread. `report` gets the state whenever it changed, and whether the user just switched
/// the microphone with this program.
pub fn start(mut choice: Choice, report: impl Fn(Mic, bool) + Send + 'static) -> Audio {
    let (orders, inbox) = mpsc::channel();
    std::thread::spawn(move || {
        let Ok(windows) = Windows::new() else {
            return report(Mic::default(), false);
        };
        let mut last = None;
        loop {
            // A device that disappears between two calls is found again on the next look.
            let mut mic = windows.look(&choice).unwrap_or_default();
            if last.as_ref() != Some(&mic) {
                report(mic.clone(), false);
                last = Some(mic.clone());
            }
            match inbox.recv_timeout(LOOK_EVERY) {
                Ok(Order::Toggle) => {
                    // What is true now counts, not what was true up to a second ago.
                    mic = windows.look(&choice).unwrap_or(mic);
                    let Some(device) = &mic.current else {
                        report(mic, true);
                        continue;
                    };
                    if windows.set_muted(device, !mic.muted).is_ok() {
                        mic.muted = !mic.muted;
                        report(mic.clone(), true);
                        last = Some(mic);
                    }
                }
                Ok(Order::Choose(new)) => choice = new,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    Audio(orders)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: &str, name: &str) -> Device {
        Device {
            id: id.into(),
            name: name.into(),
        }
    }

    #[test]
    fn the_chosen_microphone_wins_and_a_missing_one_gives_way_to_the_default() {
        let devices = [
            device("1", "Laptop"),
            device("2", "USB"),
            device("3", "Headset"),
        ];
        let picked = |id: Option<&str>, name: Option<&str>, default| {
            let choice = Choice {
                id: id.map(Into::into),
                name: name.map(Into::into),
            };
            pick(&devices, default, &choice).map(|device| device.id.as_str())
        };
        assert_eq!(picked(Some("2"), Some("Laptop"), Some("3")), Some("2"));
        assert_eq!(picked(None, Some("Laptop"), Some("3")), Some("1"));
        assert_eq!(picked(Some("9"), Some("USB"), Some("3")), Some("2"));
        assert_eq!(picked(Some("9"), Some("Gone"), Some("3")), Some("3"));
        assert_eq!(picked(None, None, None), Some("1"));
        assert_eq!(pick(&[], Some("3"), &Choice::default()), None);
    }

    /// Reads the real microphones and writes the state they already have, so nothing changes. A PC
    /// without a microphone, like a build server, passes with an empty list.
    #[test]
    fn the_real_switch_can_be_read_and_written() {
        let windows = Windows::new().unwrap();
        let Ok(mic) = windows.look(&Choice::default()) else {
            return;
        };
        let Some(device) = &mic.current else { return };
        assert!(!device.name.is_empty());
        windows.set_muted(device, mic.muted).unwrap();
        assert_eq!(windows.look(&Choice::default()).unwrap().muted, mic.muted);
    }
}
