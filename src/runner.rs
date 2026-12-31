//! Runs a model that lies on this PC, if a program that can do so is there as
//! well. Nobody has to start anything first, and nothing leaves the PC.
use crate::company::{self, Company, Mind};
use crate::net::{self, Address, Request};
use crate::store;
use crate::trouble::{Kind, Trouble};
use anyhow::{Context, Result, bail};
use std::collections::HashMap;
use std::io::Read;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::core::{HSTRING, PCWSTR};

/// Smaller files are not models that one can talk to.
const LEAST: u64 = 250_000_000;
/// Do not look around on a slow disk for longer than this.
const SEARCH: Duration = Duration::from_secs(4);
/// A large model on a slow disk takes its time.
const LOADING: Duration = Duration::from_secs(180);
/// After so many seconds without a question, the model leaves the graphics card
/// to others. The next question brings it back.
const SLEEP: u32 = 15 * 60;
/// How many words a small model has in mind at once, a large one, and both if
/// there is little memory.
const ROOM: u32 = 16_384;
const MUCH: u32 = 24_576;
const LITTLE: u32 = 8_192;
/// A model that had to start with little memory gets another chance after this.
const CHANCE: Duration = Duration::from_secs(10 * 60);
const FIXED: u32 = 3;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A model on this PC.
#[derive(Debug, Clone, PartialEq)]
pub struct Local {
    /// Such as "gemma-4-E4B-it-UD-Q4_K_M".
    pub name: String,
    pub file: PathBuf,
    /// What it needs to see pictures.
    pub eyes: Option<PathBuf>,
    /// Small models that say beforehand what a large one is going to say. With
    /// the right one of them, it is much faster.
    pub helpers: Vec<PathBuf>,
    pub bytes: u64,
    /// It fits into the graphics card.
    pub quick: bool,
}

impl Local {
    /// How large it is, as people say it.
    pub fn size(&self) -> String {
        format!("{:.1} GB", self.bytes as f64 / 1e9)
    }
}

/// How much of the graphics card a model may have. Other programs may use it
/// as well, a game for example.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Share {
    Usual,
    /// What the others leave, to the last bit.
    Rest,
    /// Nothing, so the processor does it all, which takes much longer.
    Nothing,
}

impl Share {
    fn less(self) -> Option<Self> {
        match self {
            Self::Usual => Some(Self::Rest),
            Self::Rest => Some(Self::Nothing),
            Self::Nothing => None,
        }
    }
}

struct Running {
    child: Child,
    /// Windows ends the program together with Autumn, whatever happens to her.
    _job: Job,
    name: String,
    /// The name by which somebody has asked for it.
    asked: String,
    to: Address,
    key: String,
    share: Share,
    since: Instant,
    log: PathBuf,
}

impl Running {
    /// It was started when others needed the graphics card. Perhaps they no
    /// longer do.
    fn is_cramped(&self) -> bool {
        self.share != Share::Usual && self.since.elapsed() > CHANCE
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.log);
    }
}

struct Job(HANDLE);

unsafe impl Send for Job {}

impl Drop for Job {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl Job {
    fn around(child: &Child) -> Result<Self> {
        unsafe {
            let job = Self(CreateJobObjectW(None, PCWSTR::null())?);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(job.0, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of_val(&limits) as u32)?;
            AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle()))?;
            Ok(job)
        }
    }
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);
/// The name of the model that is needed now. Starting another one is given up.
static WANTED: Mutex<String> = Mutex::new(String::new());
/// What people call the model that is being started.
static STARTING: Mutex<Option<String>> = Mutex::new(None);
/// Something that the user should know, and has not been told yet.
static NEWS: Mutex<Option<String>> = Mutex::new(None);
/// Helper files with which a model did not start.
static USELESS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn lock<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home() -> PathBuf {
    var("USERPROFILE").unwrap_or_default()
}

fn inside(folder: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path())
}

fn name_of(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// The program that runs models: the one that comes with Autumn, or one that
/// something else has brought.
pub fn program() -> Option<PathBuf> {
    const NAME: &str = "llama-server.exe";
    let here = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let own = here.iter().flat_map(|h| [h.join("llama").join(NAME), h.join(NAME)]);
    let home = home();
    let local = var("LOCALAPPDATA").unwrap_or_default();
    let packages = inside(&local.join("Microsoft/WinGet/Packages")).filter(|p| name_of(p).to_lowercase().contains("llama")).map(|p| p.join(NAME));
    let known = [
        home.join(".unsloth/llama.cpp/build/bin/Release"),
        home.join(".unsloth/llama.cpp"),
        home.join("llama.cpp/build/bin/Release"),
        home.join("llama.cpp"),
        home.join("scoop/apps/llama.cpp/current"),
        local.join("Programs/llama.cpp"),
        PathBuf::from("C:/llama.cpp/build/bin/Release"),
        PathBuf::from("C:/llama.cpp"),
    ];
    let path = std::env::var_os("PATH").unwrap_or_default();
    let anywhere: Vec<_> = std::env::split_paths(&path).map(|d| d.join(NAME)).collect();
    own.chain(known.into_iter().map(|d| d.join(NAME))).chain(packages).chain(anywhere).find(|p| p.is_file())
}

/// Folders with the files of NVIDIA that the program needs for the graphics
/// card. Unsloth, for one, keeps them somewhere else, and without them all the
/// work is left to the processor, which takes ten times as long.
fn cuda(program: &Path) -> Vec<PathBuf> {
    let has = |d: &Path| inside(d).any(|p| name_of(&p).to_lowercase().starts_with("cublas64_"));
    let Some(here) = program.parent().filter(|h| h.join("ggml-cuda.dll").is_file() && !has(h)) else { return Vec::new() };
    let home = home();
    let mut all = vec![home.join(".unsloth/studio/unsloth_studio/Lib/site-packages/torch/lib"), here.join("cuda")];
    all.extend(var("CUDA_PATH").into_iter().chain(inside(Path::new("C:/Program Files/NVIDIA GPU Computing Toolkit/CUDA"))).flat_map(|c| [c.join("bin/x64"), c.join("bin")]));
    all.extend(inside(&home.join(".lmstudio/extensions/backends/vendor")));
    all.extend(var("LOCALAPPDATA").iter().flat_map(|l| inside(&l.join("Programs/Ollama/lib/ollama"))));
    all.retain(|d| has(d));
    all
}

/// The program, with all it needs to find the graphics card.
fn command(program: &Path) -> Command {
    let mut c = Command::new(program);
    let path = std::env::var_os("PATH").unwrap_or_default();
    if let Ok(all) = std::env::join_paths(cuda(program).into_iter().chain(std::env::split_paths(&path))) {
        c.env("PATH", all);
    }
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

/// The graphics card that will do the work, such as "NVIDIA GeForce RTX 4070".
/// None if it is left to the processor. This takes a second.
pub fn card() -> Option<String> {
    let out = command(&program()?).arg("--list-devices").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let (_, list) = text.split_once("Available devices:")?;
    let first = list.lines().map(str::trim).find(|l| !l.is_empty() && *l != "(none)")?;
    let (_, name) = first.split_once(": ")?;
    Some(name.split(" (").next()?.trim().to_string())
}

/// Where people and other programs keep models.
fn folders() -> Vec<PathBuf> {
    let home = home();
    let roaming = var("APPDATA").unwrap_or_default();
    let mut all = Vec::new();
    all.extend(var("HF_HUB_CACHE"));
    all.extend(var("HUGGINGFACE_HUB_CACHE"));
    all.extend(var("HF_HOME").map(|h| h.join("hub")));
    all.extend(var("LLAMA_CACHE"));
    all.extend([".cache/huggingface/hub", ".lmstudio/models", ".cache/lm-studio/models", "models", "llama.cpp/models"].map(|p| home.join(p)));
    all.extend(["Jan/data/llamacpp/models", "Jan/data/models"].map(|p| roaming.join(p)));
    all.extend(var("LOCALAPPDATA").map(|l| l.join("llama.cpp")));
    // Two programs that let people choose the place.
    let chosen = |file: &str, field: &str| {
        let text = std::fs::read(home.join(file)).ok()?;
        serde_json::from_slice::<serde_json::Value>(&text).ok()?.get(field)?.as_str().map(PathBuf::from)
    };
    all.extend(chosen(".lmstudio/settings.json", "downloadsFolder"));
    all.extend(chosen(".unsloth/studio/cache/hub-state/manifest_migration.json", "active_hub_cache_raw"));
    // And a folder at the top of a drive whose name says it.
    let drives = unsafe { GetLogicalDrives() };
    for letter in (b'A'..=b'Z').filter(|l| drives & (1 << (l - b'A')) != 0) {
        let root = format!("{}:\\", letter as char);
        if unsafe { GetDriveTypeW(&HSTRING::from(root.as_str())) } != FIXED {
            continue;
        }
        let telling = |p: &PathBuf| {
            let n = name_of(p).to_lowercase();
            ["model", "llm", "gguf", "huggingface", "lmstudio", "lm studio"].iter().any(|w| n.contains(w))
        };
        all.extend(inside(Path::new(&root)).filter(telling));
    }
    all.retain(|p| p.is_dir());
    all.iter().enumerate().filter(|(i, p)| !all[..*i].iter().any(|q| p.starts_with(q))).map(|(_, p)| p.clone()).collect()
}

/// What a file is called without its number, if it is the first or only part of
/// a model that one can talk to.
fn title(file: &Path) -> Option<String> {
    if !file.extension()?.eq_ignore_ascii_case("gguf") {
        return None;
    }
    let mut name = file.file_stem()?.to_string_lossy().into_owned();
    if let Some((front, _)) = name.rsplit_once("-of-").filter(|(_, n)| n.bytes().all(|b| b.is_ascii_digit())) {
        let (front, number) = front.rsplit_once('-')?;
        if number.trim_start_matches('0') != "1" {
            return None;
        }
        name = front.to_string();
    }
    let low = name.to_lowercase();
    const OTHER: &[&str] = &[
        "mmproj", "mtp-", "dflash", "draft", "embed", "bge-", "rerank", "whisper", "tts", "asr", "lora", "flux", "diffusion", "vae", "clip", "t5xxl", "imatrix", "qwen-image", "wan2", "nomic", "minilm",
    ];
    if OTHER.iter().any(|w| low.starts_with(w) || low.contains(&format!("-{w}")) || (w.ends_with('-') && low.starts_with(w))) {
        return None;
    }
    // "model.gguf" says nothing, but its folder does.
    if low.starts_with("model") || low.starts_with("ggml-model") {
        name = format!("{} {name}", name_of(file.parent()?));
    }
    Some(name)
}

/// What the beginning of a model file tells: what it is, and its numbers.
#[derive(Default)]
struct Facts {
    kind: String,
    numbers: HashMap<String, u64>,
}

impl Facts {
    fn read(file: &Path) -> Option<Self> {
        let mut f = std::io::BufReader::new(std::fs::File::open(file).ok()?);
        if &bytes::<4>(&mut f)? != b"GGUF" {
            return None;
        }
        let (_version, _tensors, all) = (whole(&mut f, 4)?, whole(&mut f, 8)?, whole(&mut f, 8)?);
        let mut facts = Self::default();
        for _ in 0..all.min(500) {
            let name = text(&mut f)?;
            // All the words that it knows come now. That is long, and the end of it.
            if name.starts_with("tokenizer.") {
                break;
            }
            match whole(&mut f, 4)? {
                8 if name == "general.architecture" => facts.kind = text(&mut f)?,
                8 => {
                    text(&mut f)?;
                }
                9 => {
                    let (kind, n) = (whole(&mut f, 4)?, whole(&mut f, 8).filter(|n| *n < 1_000_000)?);
                    for _ in 0..n {
                        if kind == 8 {
                            text(&mut f)?;
                        } else {
                            whole(&mut f, width(kind)?)?;
                        }
                    }
                }
                kind => {
                    facts.numbers.insert(name, whole(&mut f, width(kind)?)?);
                }
            }
        }
        Some(facts)
    }

    fn number(&self, name: &str) -> Option<u64> {
        self.numbers.get(&format!("{}.{name}", self.kind)).copied()
    }

    /// Whether this helper has been made for a model such as that one, or for the
    /// one that it was trained from.
    fn helps(&self, model: &Self) -> bool {
        let same = self.number("embedding_length_out").is_some_and(|n| model.number("embedding_length") == Some(n));
        self.kind.strip_suffix("-assistant").is_some_and(|k| k == model.kind) && same
    }
}

/// How many bytes a number of this kind has.
fn width(kind: u64) -> Option<usize> {
    [1, 1, 2, 2, 4, 4, 4, 1, 0, 0, 8, 8, 8].get(kind as usize).copied().filter(|w| *w > 0)
}

fn bytes<const N: usize>(f: &mut impl Read) -> Option<[u8; N]> {
    let mut b = [0; N];
    f.read_exact(&mut b).ok().map(|_| b)
}

fn whole(f: &mut impl Read, width: usize) -> Option<u64> {
    let mut b = [0; 8];
    f.read_exact(&mut b[..width]).ok()?;
    Some(u64::from_le_bytes(b))
}

fn text(f: &mut impl Read) -> Option<String> {
    let n = whole(f, 8).filter(|n| *n < 1_000_000)?;
    let mut b = vec![0; n as usize];
    f.read_exact(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).into_owned())
}

/// The file that makes this model faster, if there is one on this PC.
fn helper(model: &Local) -> Option<PathBuf> {
    let own = Facts::read(&model.file)?;
    model.helpers.iter().find(|h| Facts::read(h).is_some_and(|f| f.helps(&own))).cloned()
}

/// The file that lets this model see.
fn eyes(file: &Path) -> Option<PathBuf> {
    let low = |p: &Path| name_of(p).to_lowercase();
    let first = |p: &Path| low(p).split(['-', '_', '.', ' ']).next().unwrap_or_default().to_string();
    let own = first(file);
    let beside = |d: &Path| {
        let all: Vec<PathBuf> = inside(d).filter(|p| p.extension().is_some_and(|e| e == "gguf")).collect();
        // With other models in this folder, it has to have the right name.
        let others = all.iter().any(|p| title(p).is_some() && first(p) != own);
        let eyes: Vec<&PathBuf> = all.iter().filter(|p| low(p).contains("mmproj")).collect();
        eyes.iter().find(|p| low(p).contains(&own)).or_else(|| eyes.first().filter(|_| !others)).map(|p| p.to_path_buf())
    };
    let here = file.parent()?;
    beside(here).or_else(|| beside(here.parent()?).filter(|_| !here.ends_with("models")))
}

fn memory() -> u64 {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut m) }.map_or(u64::MAX, |_| m.ullTotalPhys)
}

/// What the best graphics card has for a model. More than this goes to the
/// processor, which is much slower.
fn graphics_memory() -> u64 {
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return 0 };
    let cards = (0..8).map_while(|n| unsafe { factory.EnumAdapters1(n) }.ok());
    cards.filter_map(|c| unsafe { c.GetDesc1() }.ok()).map(|d| d.DedicatedVideoMemory as u64).max().unwrap_or(0)
}

/// Whether a graphics card with this much memory has room for the model, what
/// it has in mind, and the screen itself.
fn has_room(bytes: u64, memory: u64) -> bool {
    bytes + bytes / 8 + 900_000_000 < memory
}

fn look(folders: &[PathBuf], most: u64) -> Vec<Local> {
    let start = Instant::now();
    let room = graphics_memory();
    let mut found: Vec<(Local, Option<std::time::SystemTime>)> = Vec::new();
    let mut helpers: Vec<PathBuf> = Vec::new();
    let mut open: Vec<(PathBuf, u32)> = folders.iter().rev().map(|f| (f.clone(), 0)).collect();
    while let Some((folder, depth)) = open.pop() {
        if start.elapsed() > SEARCH {
            break;
        }
        let mut parts: Vec<PathBuf> = Vec::new();
        for p in inside(&folder) {
            if p.is_dir() {
                if depth < 7 && !matches!(name_of(&p).as_str(), "blobs" | "refs" | ".locks" | "node_modules" | ".git") {
                    open.push((p, depth + 1));
                }
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("gguf")) {
                parts.push(p);
            }
        }
        helpers.extend(parts.iter().filter(|p| name_of(p).to_lowercase().starts_with("mtp-")).cloned());
        for file in &parts {
            let Some(name) = title(file) else { continue };
            let stem = file.file_stem().unwrap_or_default().to_string_lossy();
            let whole = stem.rsplit_once("-of-").and_then(|(f, _)| f.rsplit_once('-')).map(|(f, _)| f.to_string());
            let size = |p: &Path| p.metadata().map_or(0, |m| m.len());
            let bytes = match whole {
                Some(w) => parts.iter().filter(|p| name_of(p).starts_with(&w)).map(|p| size(p)).sum(),
                None => size(file),
            };
            if bytes < LEAST || bytes > most {
                continue;
            }
            let when = file.metadata().and_then(|m| m.modified()).ok();
            let model = Local { name, file: file.clone(), eyes: eyes(file), helpers: Vec::new(), bytes, quick: has_room(bytes, room) };
            match found.iter_mut().find(|(m, _)| m.name == model.name) {
                Some(old) if old.1 < when => *old = (model, when),
                Some(_) => {}
                None => found.push((model, when)),
            }
        }
    }
    let mut found: Vec<_> = found.into_iter().map(|(m, _)| Local { helpers: helpers.clone(), ..m }).collect();
    // The best one that is quick comes first: the largest that fits into the
    // graphics card. Of the others, a smaller one is the better choice.
    found.sort_by_key(|m| (!m.quick, if m.quick { u64::MAX - m.bytes } else { m.bytes }));
    found
}

/// All models on this PC that fit into its memory.
pub fn models() -> Vec<Local> {
    look(&folders(), memory() / 10 * 8)
}

fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The one that somebody means, also as other programs write it:
/// "unsloth/Qwen3.5-9B-GGUF:UD-Q4_K_XL" or "google/gemma-4-e4b".
pub fn find(id: &str, all: &[Local]) -> Option<Local> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    if let Some(m) = all.iter().find(|m| m.name.eq_ignore_ascii_case(id)) {
        return Some(m.clone());
    }
    let (repo, kind) = id.split_once(':').unwrap_or((id, ""));
    let folder = format!("models--{}", repo.replace('/', "--")).to_lowercase();
    let path = |m: &Local| m.file.to_string_lossy().to_lowercase().replace('/', "\\");
    let fits = |m: &&Local| kind.is_empty() || plain(&m.name).contains(&plain(kind));
    let within = |m: &&Local| path(m).split('\\').any(|p| p == folder) || path(m).contains(&format!("\\{}\\", repo.to_lowercase().replace('/', "\\")));
    if let Some(m) = all.iter().filter(within).find(fits) {
        return Some(m.clone());
    }
    let short = plain(repo.rsplit('/').next().unwrap_or(repo));
    let short = short.strip_suffix("gguf").unwrap_or(&short);
    if short.len() < 5 {
        return None;
    }
    all.iter().filter(|m| plain(&m.name).starts_with(short)).find(fits).cloned()
}

/// Whether the program has ended for want of memory.
fn is_short(log: &str) -> bool {
    ["out of memory", "failed to allocate", "unable to allocate", "outofdevicememory", "bad_alloc", "does not fit", "short of its free memory"].iter().any(|w| log.contains(w))
}

/// What stands before the reason in the last words of the program.
fn reason(log: &Path) -> String {
    let text = std::fs::read(log).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let low = text.to_lowercase();
    if is_short(&low) {
        return "there is not enough memory for this model".into();
    }
    if low.contains("unknown model architecture") {
        return "the program that runs models is too old for this one".into();
    }
    let last = text.lines().rev().find(|l| l.to_lowercase().contains("error")).unwrap_or_default();
    if last.is_empty() { "the model could not be started".into() } else { last.trim().chars().take(200).collect() }
}

/// The argument that this version of the program does not know.
fn unknown(log: &Path) -> Option<String> {
    let text = std::fs::read(log).ok()?;
    let text = String::from_utf8_lossy(&text);
    let (_, after) = text.split_once("invalid argument:")?;
    after.split_whitespace().next().map(str::to_string)
}

fn launch(program: &Path, model: &Local, helper: Option<&Path>, share: Share, left_out: &[String], log: &Path) -> Result<Running> {
    // Whoever wants this port in the meantime is out of luck, and so are we.
    let port = std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let key = secret()?;
    let room = match share {
        Share::Usual if Mind::new(Company::Here).with(&model.name).small() => ROOM,
        Share::Usual => MUCH,
        _ => LITTLE,
    };
    let (room, sleep) = (room.to_string(), SLEEP.to_string());
    let port_text = port.to_string();
    let file = model.file.to_string_lossy();
    let eyes = model.eyes.as_ref().map(|e| e.to_string_lossy());
    let helper = helper.map(|h| h.to_string_lossy());
    let mut wanted: Vec<Vec<&str>> = vec![
        vec!["-m", &file],
        vec!["--host", "127.0.0.1"],
        vec!["--port", &port_text],
        vec!["-c", &room],
        vec!["--jinja"],
        vec!["--no-webui"],
        vec!["--offline"],
        vec!["--sleep-idle-seconds", &sleep],
    ];
    if let Some(e) = &eyes {
        wanted.push(vec!["--mmproj", e]);
    }
    // It takes some memory as well.
    if let Some(h) = helper.as_ref().filter(|_| share == Share::Usual) {
        wanted.push(vec!["--spec-type", "draft-mtp", "--spec-draft-model", h]);
    }
    match share {
        Share::Usual => {}
        Share::Rest => wanted.extend([vec!["--parallel", "1"], vec!["--fit-target", "300"], vec!["--no-mmproj-offload"]]),
        Share::Nothing => wanted.extend([vec!["--parallel", "1"], vec!["--device", "none"], vec!["--no-mmproj-offload"]]),
    }
    let mut command = command(program);
    command.args(wanted.iter().filter(|w| !left_out.iter().any(|l| w.contains(&l.as_str()))).flatten());
    // Web pages can reach this PC as well, but they do not know the key.
    command.env("LLAMA_API_KEY", &key);
    let out = std::fs::File::create(log)?;
    command.stdin(Stdio::null()).stdout(out.try_clone()?).stderr(out);
    let mut child = command.spawn().context("the program that runs models could not be started")?;
    let job = Job::around(&child).inspect_err(|_| {
        let _ = child.kill();
    })?;
    Ok(Running { child, _job: job, name: model.name.clone(), asked: String::new(), to: Address::read(&format!("http://127.0.0.1:{port}/v1"))?, key, share, since: Instant::now(), log: log.to_path_buf() })
}

/// Something nobody can guess.
fn secret() -> Result<String> {
    use windows::Win32::System::Com::CoCreateGuid;
    let (a, b) = unsafe { (CoCreateGuid()?, CoCreateGuid()?) };
    Ok(format!("{:032x}{:032x}", a.to_u128(), b.to_u128()))
}

/// Whether the model has been read from the disk.
fn is_ready(to: &Address) -> bool {
    let r = Request { to: to.root(), path: "/health".into(), headers: Vec::new(), body: None };
    net::fetch(r, Duration::from_secs(2)).is_ok_and(|a| a.status == 200)
}

/// Where a model can be asked that has this name in the settings, and the key
/// for it. It is started first if it does not run yet. `company` is who should
/// run it: Autumn herself, or a server that is not there. None if there is
/// nothing to start in its place.
pub fn wake(id: &str, company: Company) -> Result<Option<(Address, String)>, Trouble> {
    // It is locked while another one is being started, and that one has to give
    // up first.
    if let Ok(mut running) = RUNNING.try_lock()
        && let Some(r) = running.as_mut().filter(|r| r.asked == id && !r.is_cramped())
        && matches!(r.child.try_wait(), Ok(None))
        && is_ready(&r.to)
    {
        return Ok(Some((r.to.clone(), r.key.clone())));
    }
    let here = company == Company::Here;
    let Some(model) = program().and_then(|_| find(id, &models())) else {
        let kind = if program().is_none() { Kind::Away } else { Kind::Model };
        return if here { Err(Trouble::new(company, kind, "")) } else { Ok(None) };
    };
    let name = company::title(Company::Here, &model.name);
    *lock(&WANTED) = model.name.clone();
    *lock(&STARTING) = Some(name.clone());
    let place = ready(&model, &|| *lock(&WANTED) == model.name);
    lock(&STARTING).take_if(|s| *s == name);
    match place {
        Ok(place) => {
            let mut usual = true;
            if let Some(r) = &mut *lock(&RUNNING) {
                r.asked = id.to_string();
                usual = r.share == Share::Usual;
            }
            let mut news = Vec::new();
            if !here {
                news.push(format!("Your AI server isn't running, so I've started {name} myself."));
            }
            if !usual {
                news.push("Something else is using your graphics card, so I think more slowly for now.".into());
            }
            if !news.is_empty() {
                *lock(&NEWS) = Some(news.join(" "));
            }
            Ok(Some(place))
        }
        Err(e) => {
            let why = format!("{e:#}");
            store::note_error(&format!("{} could not be started: {why}", model.name));
            let t = match () {
                _ if why.contains("memory") => Trouble::new(company, Kind::Memory, why),
                _ if why.contains("too old") => Trouble::new(company, Kind::Told, "This model needs a newer version of llama.cpp."),
                _ => Trouble::new(company, Kind::Told, format!("I could not start {name}: {why}.")),
            };
            if here { Err(t) } else { Ok(None) }
        }
    }
}

/// What people call the model that is being started at the moment.
pub fn starting() -> Option<String> {
    lock(&STARTING).clone()
}

/// Something new that the user should know. It is only told once.
pub fn news() -> Option<String> {
    lock(&NEWS).take()
}

/// The model that Autumn has started is still to be found there.
pub fn serves(at: &Address) -> bool {
    RUNNING.try_lock().is_ok_and(|r| r.as_ref().is_some_and(|r| r.to == *at))
}

/// Stands for the place of a model until that is known. Nobody listens there.
pub fn nowhere() -> Address {
    Address::read("http://127.0.0.1:9").expect("this is an address")
}

/// Where this model can be asked, and the key for it. It is started first if
/// it does not run yet, which takes some seconds. `go_on` says whether anybody
/// still waits for it.
pub fn ready(model: &Local, go_on: &dyn Fn() -> bool) -> Result<(Address, String)> {
    let mut running = lock(&RUNNING);
    if let Some(r) = running.as_mut().filter(|r| r.name == model.name && !r.is_cramped())
        && matches!(r.child.try_wait(), Ok(None))
        && is_ready(&r.to)
    {
        return Ok((r.to.clone(), r.key.clone()));
    }
    *running = None;
    let program = program().context("there is no program on this PC that can run a model")?;
    let log = std::env::temp_dir().join(format!("autumn-model-{}.log", std::process::id()));
    let mut left_out: Vec<String> = Vec::new();
    let helper = helper(model).filter(|h| !lock(&USELESS).contains(h));
    let (mut start, mut share) = (Instant::now(), Share::Usual);
    'again: loop {
        let mut new = launch(&program, model, helper.as_deref(), share, &left_out, &log)?;
        loop {
            std::thread::sleep(Duration::from_millis(100));
            if let Ok(Some(_)) = new.child.try_wait() {
                // An older version knows less, and does well without.
                if let Some(u) = unknown(&log).filter(|u| !left_out.contains(u) && left_out.len() < 9) {
                    left_out.push(u);
                    continue 'again;
                }
                let words = std::fs::read(&log).map(|b| String::from_utf8_lossy(&b).to_lowercase()).unwrap_or_default();
                // Whatever is wrong, it may be the helper. That must not take any
                // time away from the model.
                if let Some(h) = helper.as_ref().filter(|_| share == Share::Usual && !left_out.iter().any(|l| l.starts_with("--spec"))) {
                    left_out.push("--spec-type".into());
                    if !is_short(&words) {
                        lock(&USELESS).push(h.clone());
                    }
                    start = Instant::now();
                    continue 'again;
                }
                // These may be the eyes of another model. It is better blind than not there.
                if model.eyes.is_some() && !is_short(&words) && !left_out.iter().any(|l| l == "--mmproj") {
                    left_out.push("--mmproj".into());
                    continue 'again;
                }
                match share.less().filter(|_| is_short(&words)) {
                    Some(less) => share = less,
                    None => {
                        let _ = std::fs::copy(&log, std::env::temp_dir().join("autumn-model.log"));
                        bail!("{}", reason(&log))
                    }
                }
                continue 'again;
            }
            if is_ready(&new.to) {
                let place = (new.to.clone(), new.key.clone());
                *running = Some(new);
                return Ok(place);
            }
            if start.elapsed() > LOADING {
                bail!("the model took too long to start");
            }
            if !go_on() {
                bail!("nobody waits for the model any more");
            }
        }
    }
}

/// The name of the model that runs now.
pub fn running() -> Option<String> {
    let mut r = lock(&RUNNING);
    if r.as_mut().is_some_and(|r| !matches!(r.child.try_wait(), Ok(None))) {
        *r = None;
    }
    r.as_ref().map(|r| r.name.clone())
}

/// The program that Autumn has started has come to its end by itself.
pub fn has_died() -> bool {
    RUNNING.try_lock().is_ok_and(|mut r| r.as_mut().is_some_and(|r| !matches!(r.child.try_wait(), Ok(None))))
}

/// Give its memory back.
pub fn stop() {
    lock(&WANTED).clear();
    *lock(&RUNNING) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(file: &str) -> Local {
        let file = PathBuf::from(file);
        Local { name: title(&file).unwrap(), file, eyes: None, helpers: vec![], bytes: 5_000_000_000, quick: false }
    }

    #[test]
    fn knows_what_one_can_talk_to() {
        let t = |s: &str| title(Path::new(s));
        assert_eq!(t("D:/m/gemma-4-E4B-it-UD-IQ2_M.gguf").unwrap(), "gemma-4-E4B-it-UD-IQ2_M");
        assert_eq!(t("D:/m/Big-Q4-00001-of-00003.gguf").unwrap(), "Big-Q4");
        assert_eq!(t("D:/m/My-Model/model.gguf").unwrap(), "My-Model model");
        assert_eq!(t("D:/m/tts-pilot-talks-7b.gguf"), None);
        for other in ["mmproj-BF16.gguf", "mtp-gemma-4-E4B-it.gguf", "dflash-Qwen4-Q8_0.gguf", "Big-Q4-00002-of-00003.gguf", "bge-small-en-v1.5-q8.gguf", "qwen3-embedding.gguf", "flux2-dev-Q4.gguf", "model.safetensors", "notes.txt"] {
            assert_eq!(t(other), None, "{other}");
        }
    }

    #[test]
    fn finds_the_model_by_the_names_of_others() {
        let all = [
            model(r"D:\hub\models--U2DIA--gemma4-particle-edu-e4b\snapshots\3d\gemma4-physics-edu-Q4_K_M.gguf"),
            model(r"D:\hub\models--unsloth--Qwen3.5-9B-GGUF\snapshots\38\Qwen3.5-9B-UD-Q4_K_XL.gguf"),
            model(r"C:\Users\a\.lmstudio\models\lmstudio-community\gemma-4-E4B-it-GGUF\gemma-4-E4B-it-Q4_K_M.gguf"),
        ];
        let f = |id: &str| find(id, &all).map(|m| m.name);
        assert_eq!(f("U2DIA/gemma4-particle-edu-e4b").unwrap(), "gemma4-physics-edu-Q4_K_M");
        assert_eq!(f("unsloth/Qwen3.5-9B-GGUF:UD-Q4_K_XL").unwrap(), "Qwen3.5-9B-UD-Q4_K_XL");
        assert_eq!(f("Qwen3.5-9B-UD-Q4_K_XL").unwrap(), "Qwen3.5-9B-UD-Q4_K_XL");
        assert_eq!(f("google/gemma-4-e4b").unwrap(), "gemma-4-E4B-it-Q4_K_M");
        assert_eq!(f("lmstudio-community/gemma-4-E4B-it-GGUF").unwrap(), "gemma-4-E4B-it-Q4_K_M");
        assert_eq!(f("unsloth/Qwen3.5-9B-GGUF:Q8_0"), None);
        assert_eq!(f("qwen"), None);
        assert_eq!(f("gpt-6-sol"), None);
        assert_eq!(f(""), None);
    }

    #[test]
    fn nobody_gets_the_eyes_of_another() {
        let d = std::env::temp_dir().join(format!("autumn-eyes-{}", std::process::id()));
        let make = |all: &[&str]| {
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            all.iter().for_each(|n| std::fs::write(d.join(n), "").unwrap());
        };
        let seen = |n: &str| eyes(&d.join(n)).map(|p| name_of(&p));
        make(&["gemma-4-E4B-it-Q4.gguf", "gemma-4-E4B-it-UD-IQ2_M.gguf", "mmproj-BF16.gguf"]);
        assert_eq!(seen("gemma-4-E4B-it-UD-IQ2_M.gguf").as_deref(), Some("mmproj-BF16.gguf"));
        make(&["gemma-4-E4B-it-Q4.gguf", "qwen3.5-9b.gguf", "mmproj-qwen3.5-9b.gguf"]);
        assert_eq!((seen("gemma-4-E4B-it-Q4.gguf"), seen("qwen3.5-9b.gguf").as_deref()), (None, Some("mmproj-qwen3.5-9b.gguf")));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn finds_the_helper_that_was_made_for_a_model() {
        // As such a file begins: numbers, texts and lists, then all the words.
        let make = |kind: &str, field: &str, size: u32| {
            let text = |s: &str| [&(s.len() as u64).to_le_bytes()[..], s.as_bytes()].concat();
            let mut b = [b"GGUF", &3u32.to_le_bytes()[..], &9u64.to_le_bytes(), &6u64.to_le_bytes()].concat();
            b.extend([text("general.architecture"), 8u32.to_le_bytes().to_vec(), text(kind)].concat());
            b.extend([text("general.tags"), 9u32.to_le_bytes().to_vec(), 8u32.to_le_bytes().to_vec(), 2u64.to_le_bytes().to_vec(), text("a"), text("bc")].concat());
            b.extend([text("general.flags"), 9u32.to_le_bytes().to_vec(), 7u32.to_le_bytes().to_vec(), 3u64.to_le_bytes().to_vec(), vec![1, 0, 1]].concat());
            b.extend([text("general.temp"), 6u32.to_le_bytes().to_vec(), 1f32.to_le_bytes().to_vec()].concat());
            b.extend([text(&format!("{kind}.{field}")), 4u32.to_le_bytes().to_vec(), size.to_le_bytes().to_vec()].concat());
            b.extend([text("tokenizer.ggml.tokens"), 9u32.to_le_bytes().to_vec()].concat());
            b
        };
        let d = std::env::temp_dir().join(format!("autumn-helper-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let put = |name: &str, bytes: Vec<u8>| {
            std::fs::write(d.join(name), bytes).unwrap();
            d.join(name)
        };
        let small = put("mtp-small.gguf", make("gemma4-assistant", "embedding_length_out", 1536));
        let right = put("mtp-right.gguf", make("gemma4-assistant", "embedding_length_out", 2560));
        let broken = put("mtp-broken.gguf", b"GGUF\x03".to_vec());
        let of = |file: PathBuf| helper(&Local { name: "x".into(), file, eyes: None, helpers: vec![broken.clone(), small.clone(), right.clone()], bytes: 0, quick: true });
        assert_eq!(of(put("a.gguf", make("gemma4", "embedding_length", 2560))), Some(right.clone()));
        assert_eq!(of(put("b.gguf", make("gemma4", "embedding_length", 3840))), None);
        assert_eq!(of(put("c.gguf", make("qwen35", "embedding_length", 2560))), None);
        assert_eq!(of(d.join("nothing.gguf")), None);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn knows_what_fits_into_a_graphics_card() {
        let six = 6_300_000_000;
        assert!(has_room(3_550_000_000, six) && !has_room(5_340_000_000, six) && !has_room(100, 0));
        assert!(has_room(5_970_000_000, 8_400_000_000));
    }

    #[test]
    fn understands_why_it_did_not_start() {
        let log = std::env::temp_dir().join(format!("autumn-runner-test-{}.log", std::process::id()));
        std::fs::write(&log, "error: invalid argument: --sleep-idle-seconds\n").unwrap();
        assert_eq!(unknown(&log).unwrap(), "--sleep-idle-seconds");
        std::fs::write(&log, "ggml_vulkan: Device memory allocation failed\nerror: ErrorOutOfDeviceMemory\n").unwrap();
        assert_eq!(reason(&log), "there is not enough memory for this model");
        std::fs::write(&log, "loading\nE srv load_model: error: file is broken\n").unwrap();
        assert!(reason(&log).contains("file is broken"));
        let _ = std::fs::remove_file(&log);
    }
}
