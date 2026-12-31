//! The microphone, open for as long as Autumn listens. Windows removes steady
//! noise from its sound and, where it can, what the PC itself is playing. If a
//! microphone is unplugged, listening goes on with another one.
use anyhow::{Context, Result, bail};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Devices::FunctionDiscovery::{PKEY_Device_ContainerId, PKEY_Device_EnumeratorName, PKEY_Device_FriendlyName};
use windows::Win32::Foundation::{CloseHandle, HANDLE, PROPERTYKEY};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::{PropVariantToStringAlloc, PropVariantToUInt32WithDefault};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{CreateEventW, GetCurrentProcessId, WaitForSingleObject};
use windows::core::{GUID, HSTRING, Interface, PWSTR};

/// Samples per second. Speech recognition gets nothing else: it ends the whole
/// program if this ever changes.
pub const RATE: u32 = 16_000;
/// A microphone that delivers nothing for this long, not even silence, is gone.
/// One that is connected by Bluetooth can take seconds to begin.
const DEAD: Duration = Duration::from_secs(6);
/// How often to look whether another microphone should be used, or has come back.
const LOOK: Duration = Duration::from_secs(1);
/// In units of 100 nanoseconds.
const BUFFER: i64 = 10_000_000;
/// `AUDIO_EFFECT_TYPE_ACOUSTIC_ECHO_CANCELLATION`
const NO_ECHO: GUID = GUID::from_u128(0x6f64adbe_8211_11e2_8c70_2c27d7f001fa);

/// How much the microphone hears of what the PC itself is playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Echo {
    /// Nothing: there are headphones, or no loudspeakers at all.
    None,
    /// Hardly anything: Windows takes it out.
    Removed,
    Full,
}

pub enum Sound {
    /// Another microphone is open.
    Opened(Echo),
    /// Mono sound.
    Samples(Vec<f32>),
    /// There is no usable microphone at the moment, and why.
    Lost(String),
}

/// The ID of a microphone that failed again and again. Every other real one
/// comes first, until it was taken away or the user chooses one.
static BROKEN: Mutex<String> = Mutex::new(String::new());

fn broken() -> MutexGuard<'static, String> {
    BROKEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether somebody is recording as well, and whether the PC is playing sound.
/// Kept up to date while a microphone is open.
static CALL: AtomicBool = AtomicBool::new(false);
static MUSIC: AtomicBool = AtomicBool::new(false);
/// How many samples have been delivered so far.
static SENT: AtomicU64 = AtomicU64::new(0);

pub fn sent() -> u64 {
    SENT.load(Ordering::Relaxed)
}

/// True during a call or while anything else is recording. Then the people who
/// speak do not mean Autumn.
pub fn in_call() -> bool {
    CALL.load(Ordering::Relaxed)
}

/// True if the PC is playing something, which may be Autumn's voice.
pub fn playing() -> bool {
    MUSIC.load(Ordering::Relaxed)
}

/// Closes the microphone when it is dropped.
pub struct Microphone(Arc<AtomicBool>);

impl Drop for Microphone {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Microphone {
    /// `wish` is the ID of the microphone to use while it is there.
    pub fn open(tx: Sender<Sound>, wish: String) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let over = stop.clone();
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let (mut fails, mut tried) = (0, String::new());
            broken().clear();
            while !over.load(Ordering::Relaxed) {
                if let Err(e) = capture(&tx, &wish, &over, &mut fails, &mut tried) {
                    // A call may go on without her.
                    CALL.store(is_call(&recording()), Ordering::Relaxed);
                    MUSIC.store(false, Ordering::Relaxed);
                    // The first time may be a headset that has changed its mode.
                    // Another microphone may be plugged in at any time.
                    fails += 1;
                    if fails == 2 {
                        let _ = tx.send(Sound::Lost(e.to_string()));
                    }
                    if fails > 2 {
                        *broken() = std::mem::take(&mut tried);
                    }
                    let begin = Instant::now();
                    while begin.elapsed() < LOOK && !over.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                }
            }
            CALL.store(false, Ordering::Relaxed);
            MUSIC.store(false, Ordering::Relaxed);
        });
        Self(stop)
    }
}

struct Event(HANDLE);

impl Drop for Event {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn take(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        s
    }
}

pub(crate) fn id(d: &IMMDevice) -> String {
    unsafe { d.GetId() }.map(take).unwrap_or_default()
}

fn text(d: &IMMDevice, key: &PROPERTYKEY) -> String {
    let value = unsafe { d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(key)).and_then(|v| PropVariantToStringAlloc(&v)) };
    value.map(take).unwrap_or_default()
}

/// How much of what this device plays gets into a microphone, as long as
/// nobody takes it out. `mic` is that microphone.
fn leaks(d: &IMMDevice, mic: &IMMDevice) -> Echo {
    // Both are parts of one thing that somebody wears, and not of the PC itself,
    // whose number begins like this.
    let worn = || {
        let of = |d| text(d, &PKEY_Device_ContainerId);
        !of(d).is_empty() && !of(d).starts_with("{00000000-0000-0000-") && of(d) == of(mic)
    };
    let kind = unsafe { d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&PKEY_AudioEndpoint_FormFactor)) };
    match kind.map(|v| unsafe { PropVariantToUInt32WithDefault(&v, UnknownFormFactor.0 as u32) }) {
        Ok(k) if k == Headset.0 as u32 || (k == Headphones.0 as u32 && worn()) => Echo::None,
        // Loudspeakers go into that socket as well. So she takes her own words
        // out, but what the PC plays does not count as somebody speaking.
        Ok(k) if k == Headphones.0 as u32 => Echo::Removed,
        _ => Echo::Full,
    }
}

fn devices() -> Result<IMMDeviceEnumerator> {
    Ok(unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?)
}

fn microphones(all: &IMMDeviceEnumerator) -> Result<Vec<IMMDevice>> {
    unsafe {
        let list = all.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        Ok((0..list.GetCount()?).filter_map(|i| list.Item(i).ok()).collect())
    }
}

/// How good a microphone is for listening all the time, by the part of Windows
/// that looks after it. `usual` is the one that other programs use.
fn rank(port: &str, wished: bool, usual: bool, broken: bool) -> u32 {
    match port {
        // Not a real one. It may be silent for ever.
        "ROOT" | "SWD" if !wished => 0,
        _ if broken => 1,
        _ if wished => 9,
        // A headset is always close to the mouth. While its microphone is open,
        // everything in it sounds like a telephone, but the user prefers this.
        "BTHHFENUM" | "BTHLEENUM" | "BTHENUM" => 4 + u32::from(usual),
        _ => 2 + u32::from(usual),
    }
}

fn pick(all: &IMMDeviceEnumerator, wish: &str) -> Result<IMMDevice> {
    let usual = unsafe { all.GetDefaultAudioEndpoint(eCapture, eConsole) }.map(|d| id(&d)).unwrap_or_default();
    let broken = broken().clone();
    let best = microphones(all)?.into_iter().max_by_key(|d| {
        let me = id(d);
        rank(&text(d, &PKEY_Device_EnumeratorName), me == wish, me == usual, me == broken)
    });
    best.context("no microphone was found")
}

/// The ID and the name of every microphone.
pub fn all() -> Vec<(String, String)> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let list = devices().and_then(|all| microphones(&all)).unwrap_or_default();
    list.iter().map(|d| (id(d), text(d, &PKEY_Device_FriendlyName))).collect()
}

/// The ID of the microphone that is used if the user has chosen none.
pub fn best() -> Option<String> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    devices().and_then(|all| pick(&all, "")).ok().map(|d| id(&d))
}

/// Whether the microphone that `Microphone::open` takes is switched off in
/// Windows.
pub fn muted(wish: &str) -> bool {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let look = |d: IMMDevice| Ok(unsafe { d.Activate::<Endpoints::IAudioEndpointVolume>(CLSCTX_ALL, None)?.GetMute()? }.as_bool());
    devices().and_then(|all| pick(&all, wish)).and_then(look).unwrap_or(false)
}

/// The processes that are recording at the moment.
pub fn recording() -> Vec<u32> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    devices().map(|all| recorders(&all)).unwrap_or_default()
}

fn recorders(all: &IMMDeviceEnumerator) -> Vec<u32> {
    let look = || -> Result<Vec<u32>> {
        let mut found = Vec::new();
        for d in microphones(all)? {
            unsafe {
                let manager: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
                let list = manager.GetSessionEnumerator()?;
                for i in 0..list.GetCount()? {
                    let session: IAudioSessionControl2 = list.GetSession(i)?.cast()?;
                    let pid = session.GetProcessId().unwrap_or(0);
                    if session.GetState()? == AudioSessionStateActive && pid != 0 && pid != GetCurrentProcessId() {
                        found.push(pid);
                    }
                }
            }
        }
        Ok(found)
    };
    look().unwrap_or_default()
}

/// Programs that keep a microphone open without anybody being on the phone.
const ALWAYS: &[&str] = &["nvidia broadcast", "nvcontainer", "nahimicservice", "voicemeeter", "svchost", "audiodg", "steelseriessonar", "rtkauduservice64"];

/// Whether one of these is a program in which people talk to each other.
fn is_call(pids: &[u32]) -> bool {
    pids.iter().any(|&p| {
        let path = crate::win::program(p).unwrap_or_default().to_lowercase();
        let name = path.rsplit(['\\', '/']).next().unwrap_or_default().trim_end_matches(".exe");
        !name.is_empty() && !ALWAYS.contains(&name)
    })
}

/// Windows has only a number for this.
const GONE: &str = "the microphone was disconnected";

/// Deliver sound until listening ends or another microphone takes over. `fails`
/// goes back to 0 as soon as there is any, and `tried` is the microphone.
fn capture(tx: &Sender<Sound>, wish: &str, over: &AtomicBool, fails: &mut u32, tried: &mut String) -> Result<()> {
    tried.clear();
    let all = devices()?;
    let device = pick(&all, wish)?;
    let speakers = || unsafe { all.GetDefaultAudioEndpoint(eRender, eConsole) }.ok();
    let (mine, output) = (id(&device), speakers());
    tried.clone_from(&mine);
    unsafe {
        // Not every microphone has a mode for speech.
        let client = start(&device, AudioCategory_Speech, output.as_ref()).or_else(|_| start(&device, AudioCategory_Other, output.as_ref()))?;
        let event = Event(CreateEventW(None, false, false, None)?);
        client.SetEventHandle(event.0)?;
        let reader: IAudioCaptureClient = client.GetService()?;
        client.Start().context("the microphone could not be started")?;
        let echo = match output.as_ref().map(|o| leaks(o, &device)) {
            Some(Echo::Full) if removes_echo(&client) => Echo::Removed,
            Some(e) => e,
            None => Echo::None,
        };
        // Tells how loud the PC is, without anything being recorded.
        let meter = output.as_ref().and_then(|o| o.Activate::<Endpoints::IAudioMeterInformation>(CLSCTX_ALL, None).ok());
        let output = output.as_ref().map(id);
        let (mut last, mut looked, mut opened) = (Instant::now(), Instant::now(), false);
        while !over.load(Ordering::Relaxed) {
            WaitForSingleObject(event.0, 100);
            while reader.GetNextPacketSize().context(GONE)? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                reader.GetBuffer(&mut data, &mut frames, &mut flags, None, None).context(GONE)?;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null();
                let samples = if silent { vec![0.0; frames as usize] } else { std::slice::from_raw_parts(data.cast::<f32>(), frames as usize).to_vec() };
                reader.ReleaseBuffer(frames).context(GONE)?;
                if frames > 0 {
                    (last, *fails) = (Instant::now(), 0);
                    // Some can be opened, but never deliver anything.
                    if !std::mem::replace(&mut opened, true) {
                        let _ = tx.send(Sound::Opened(echo));
                    }
                    SENT.fetch_add(u64::from(frames), Ordering::Relaxed);
                    if tx.send(Sound::Samples(samples)).is_err() {
                        over.store(true, Ordering::Relaxed);
                        return Ok(());
                    }
                }
            }
            if last.elapsed() > DEAD {
                bail!("the microphone delivers no sound");
            }
            if looked.elapsed() > LOOK {
                looked = Instant::now();
                CALL.store(is_call(&recorders(&all)), Ordering::Relaxed);
                MUSIC.store(meter.as_ref().is_some_and(|m| m.GetPeakValue().is_ok_and(|p| p > 0.003)), Ordering::Relaxed);
                // One that comes back may work again.
                let gone = |old: &str| microphones(&all).is_ok_and(|list| list.iter().all(|d| id(d) != old));
                let old = broken().clone();
                if !old.is_empty() && gone(&old) {
                    broken().clear();
                }
                let other = pick(&all, wish).is_ok_and(|d| id(&d) != mine);
                if other || speakers().as_ref().map(id) != output {
                    break;
                }
            }
        }
        let _ = client.Stop();
        Ok(())
    }
}

fn start(device: &IMMDevice, category: AUDIO_STREAM_CATEGORY, output: Option<&IMMDevice>) -> Result<IAudioClient2> {
    unsafe {
        let client: IAudioClient2 = device
            .Activate(CLSCTX_ALL, None)
            .context("the microphone is not available (check Settings > Privacy & security > Microphone)")?;
        let properties = AudioClientProperties { cbSize: size_of::<AudioClientProperties>() as u32, eCategory: category, ..Default::default() };
        client.SetClientProperties(&properties)?;
        // Windows converts whatever the microphone delivers.
        let format = WAVEFORMATEX { wFormatTag: 3, nChannels: 1, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 4, nBlockAlign: 4, wBitsPerSample: 32, cbSize: 0 };
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_NOPERSIST | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER, 0, &format, None).context("the microphone could not be opened")?;
        // Both of these are optional. Other programs must not become quieter,
        // and what these loudspeakers play is the echo to remove.
        if let Ok(c) = client.GetService::<IAudioClientDuckingControl>() {
            let _ = c.SetDuckingOptionsForCurrentStream(AUDIO_DUCKING_OPTIONS_DO_NOT_DUCK_OTHER_STREAMS);
        }
        if let (Ok(c), Some(o)) = (client.GetService::<IAcousticEchoCancellationControl>(), output) {
            let _ = c.SetEchoCancellationRenderEndpoint(&HSTRING::from(id(o)));
        }
        Ok(client)
    }
}

fn removes_echo(client: &IAudioClient2) -> bool {
    unsafe {
        let (mut list, mut n) = (std::ptr::null_mut(), 0);
        let Ok(manager) = client.GetService::<IAudioEffectsManager>() else { return false };
        if manager.GetAudioEffects(&mut list, &mut n).is_err() || list.is_null() {
            return false;
        }
        let yes = std::slice::from_raw_parts(list, n as usize).iter().any(|e| e.id == NO_ECHO && e.state == AUDIO_EFFECT_STATE_ON);
        CoTaskMemFree(Some(list.cast()));
        yes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_most_useful_microphone() {
        let best = |list: &[(&str, bool, bool)]| (0..list.len()).max_by_key(|&i| rank(list[i].0, list[i].1, list[i].2, false)).unwrap();
        let (headset, laptop, phone) = ("BTHHFENUM", "HDAUDIO", "ROOT");
        assert_eq!(best(&[(laptop, false, false), (headset, false, true), (phone, false, false)]), 1);
        assert_eq!(best(&[(headset, false, false), (laptop, false, true)]), 0);
        assert_eq!(best(&[(headset, false, true), (laptop, true, false)]), 1, "the user knows best");
        assert_eq!(best(&[(laptop, false, false), (phone, false, true)]), 0);
        assert_eq!(best(&[("USB", false, true), (laptop, false, false)]), 0);
        // One that does not work comes after every real one, and before the others.
        let broken = rank(headset, true, true, true);
        assert!(broken < rank(laptop, false, false, false) && broken > rank(phone, false, true, false));
    }
}
