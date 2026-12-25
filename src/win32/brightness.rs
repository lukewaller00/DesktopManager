use crate::win32::utf16_to_string;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetMonitorContrast,
    GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR,
    SetMonitorBrightness, SetMonitorContrast, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};

#[derive(Debug, Clone, Default)]
pub struct DdcState {
    pub supported: bool,
    pub min: u32,
    pub current: u32,
    pub max: u32,
    pub contrast_supported: bool,
    pub contrast_min: u32,
    pub contrast_current: u32,
    pub contrast_max: u32,
    pub last_error: Option<String>,
}

enum DdcCommand {
    RefreshAll,
    SetBrightness { device_name: String, percent: u32 },
    SetContrast { device_name: String, percent: u32 },
    Shutdown,
}

#[derive(Clone)]
pub struct BrightnessWorker {
    tx: mpsc::Sender<DdcCommand>,
    states: Arc<Mutex<HashMap<String, DdcState>>>,
    version: Arc<AtomicU64>,
}

impl BrightnessWorker {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel::<DdcCommand>();
        let states = Arc::new(Mutex::new(HashMap::new()));
        let version = Arc::new(AtomicU64::new(0));
        let states_bg = Arc::clone(&states);
        let version_bg = Arc::clone(&version);

        thread::Builder::new()
            .name("ddc-brightness-worker".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                worker_loop(rx, states_bg, version_bg);
            })
            .expect("spawn ddc worker");

        let worker = Self {
            tx,
            states,
            version,
        };
        worker.refresh_all();
        worker
    }

    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }

    pub fn refresh_all(&self) {
        let _ = self.tx.send(DdcCommand::RefreshAll);
    }

    pub fn set_brightness(&self, device_name: String, percent: u32) {
        let _ = self.tx.send(DdcCommand::SetBrightness {
            device_name,
            percent: percent.min(100),
        });
    }

    pub fn set_contrast(&self, device_name: String, percent: u32) {
        let _ = self.tx.send(DdcCommand::SetContrast {
            device_name,
            percent: percent.min(100),
        });
    }

    pub fn snapshot(&self) -> HashMap<String, DdcState> {
        self.states.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(DdcCommand::Shutdown);
    }
}

fn worker_loop(
    rx: mpsc::Receiver<DdcCommand>,
    states: Arc<Mutex<HashMap<String, DdcState>>>,
    version: Arc<AtomicU64>,
) {
    while let Ok(first_cmd) = rx.recv() {
        let mut pending = vec![first_cmd];
        while let Ok(cmd) = rx.try_recv() {
            pending.push(cmd);
        }

        let mut do_refresh = false;
        let mut latest_brightness: HashMap<String, u32> = HashMap::new();
        let mut latest_contrast: HashMap<String, u32> = HashMap::new();
        let mut should_exit = false;

        for cmd in pending {
            match cmd {
                DdcCommand::RefreshAll => do_refresh = true,
                DdcCommand::SetBrightness {
                    device_name,
                    percent,
                } => {
                    latest_brightness.insert(device_name, percent);
                }
                DdcCommand::SetContrast {
                    device_name,
                    percent,
                } => {
                    latest_contrast.insert(device_name, percent);
                }
                DdcCommand::Shutdown => should_exit = true,
            }
        }

        if should_exit {
            break;
        }

        if do_refresh {
            let fresh = read_all_ddc_states();
            if let Ok(mut guard) = states.lock() {
                *guard = fresh;
                version.fetch_add(1, Ordering::Release);
            }
        }

        for (dev, pct) in latest_brightness {
            let res = apply_ddc_brightness(&dev, pct);
            if let Ok(mut guard) = states.lock() {
                let entry = guard.entry(dev).or_default();
                match res {
                    Ok(actual) => {
                        entry.current = actual;
                        entry.last_error = None;
                    }
                    Err(e) => {
                        entry.last_error = Some(e);
                    }
                }
                version.fetch_add(1, Ordering::Release);
            }
        }

        for (dev, pct) in latest_contrast {
            let res = apply_ddc_contrast(&dev, pct);
            if let Ok(mut guard) = states.lock() {
                let entry = guard.entry(dev).or_default();
                match res {
                    Ok(actual) => {
                        entry.contrast_current = actual;
                        entry.last_error = None;
                    }
                    Err(e) => {
                        entry.last_error = Some(e);
                    }
                }
                version.fetch_add(1, Ordering::Release);
            }
        }
    }
}

unsafe extern "system" fn enum_monitor_cb(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<(String, HMONITOR)>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(hmonitor, &mut info.monitorInfo as *mut _).as_bool() {
        let name = utf16_to_string(&info.szDevice);
        list.push((name, hmonitor));
    }
    BOOL(1)
}

fn enumerate_hmonitors() -> Vec<(String, HMONITOR)> {
    let mut list: Vec<(String, HMONITOR)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_monitor_cb),
            LPARAM(&mut list as *mut _ as isize),
        );
    }
    list
}

fn with_physical_monitors<F, R>(hmonitor: HMONITOR, f: F) -> Result<R, String>
where
    F: FnOnce(&[PHYSICAL_MONITOR]) -> Result<R, String>,
{
    let mut count = 0u32;
    unsafe {
        GetNumberOfPhysicalMonitorsFromHMONITOR(hmonitor, &mut count)
            .map_err(|e| format!("GetNumberOfPhysicalMonitors failed: {}", e))?;
        if count == 0 {
            return Err("No physical monitors returned".to_string());
        }
        let mut pms = vec![PHYSICAL_MONITOR::default(); count as usize];
        GetPhysicalMonitorsFromHMONITOR(hmonitor, &mut pms)
            .map_err(|e| format!("GetPhysicalMonitors failed: {}", e))?;
        let result = f(&pms);
        let _ = DestroyPhysicalMonitors(&pms);
        result
    }
}

fn read_all_ddc_states() -> HashMap<String, DdcState> {
    let mut map = HashMap::new();
    for (dev_name, hmon) in enumerate_hmonitors() {
        let state = with_physical_monitors(hmon, |pms| {
            let pm = pms[0];
            let mut min = 0u32;
            let mut cur = 0u32;
            let mut max = 0u32;
            let b_ok = unsafe { GetMonitorBrightness(pm.hPhysicalMonitor, &mut min, &mut cur, &mut max) };

            let mut c_min = 0u32;
            let mut c_cur = 0u32;
            let mut c_max = 0u32;
            let c_ok = unsafe {
                GetMonitorContrast(pm.hPhysicalMonitor, &mut c_min, &mut c_cur, &mut c_max)
            };

            let supported = b_ok != 0 && max > min;
            let contrast_supported = c_ok != 0 && c_max > c_min;

            let err = if !supported {
                Some("DDC/CI brightness not supported or disabled in monitor OSD".to_string())
            } else {
                None
            };

            Ok(DdcState {
                supported,
                min,
                current: cur,
                max,
                contrast_supported,
                contrast_min: c_min,
                contrast_current: c_cur,
                contrast_max: c_max,
                last_error: err,
            })
        })
        .unwrap_or_else(|e| DdcState {
            supported: false,
            last_error: Some(e),
            ..Default::default()
        });
        map.insert(dev_name, state);
    }
    map
}

fn apply_ddc_brightness(device_name: &str, percent: u32) -> Result<u32, String> {
    let (_, hmon) = enumerate_hmonitors()
        .into_iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(device_name))
        .ok_or_else(|| format!("Monitor {} not found", device_name))?;

    with_physical_monitors(hmon, |pms| {
        let pm = pms[0];
        let mut min = 0u32;
        let mut cur = 0u32;
        let mut max = 100u32;
        let ok = unsafe { GetMonitorBrightness(pm.hPhysicalMonitor, &mut min, &mut cur, &mut max) };
        if ok == 0 || max <= min {
            return Err("DDC/CI brightness unsupported".to_string());
        }
        let target = min + ((max - min) * percent.min(100)) / 100;
        let set_ok = unsafe { SetMonitorBrightness(pm.hPhysicalMonitor, target) };
        if set_ok == 0 {
            Err("SetMonitorBrightness failed".to_string())
        } else {
            Ok(target)
        }
    })
}

fn apply_ddc_contrast(device_name: &str, percent: u32) -> Result<u32, String> {
    let (_, hmon) = enumerate_hmonitors()
        .into_iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(device_name))
        .ok_or_else(|| format!("Monitor {} not found", device_name))?;

    with_physical_monitors(hmon, |pms| {
        let pm = pms[0];
        let mut min = 0u32;
        let mut cur = 0u32;
        let mut max = 100u32;
        let ok = unsafe { GetMonitorContrast(pm.hPhysicalMonitor, &mut min, &mut cur, &mut max) };
        if ok == 0 || max <= min {
            return Err("DDC/CI contrast unsupported".to_string());
        }
        let target = min + ((max - min) * percent.min(100)) / 100;
        let set_ok = unsafe { SetMonitorContrast(pm.hPhysicalMonitor, target) };
        if set_ok == 0 {
            Err("SetMonitorContrast failed".to_string())
        } else {
            Ok(target)
        }
    })
}
