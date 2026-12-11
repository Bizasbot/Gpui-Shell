//! Reads the numbers of the Dashboard's SESSION card straight from disk and
//! from `engram`, the way Gentleman Terminal's rail does, without needing it
//! to run: consumption and skill reads from Gentle Shell's session logs,
//! installed skills, configured MCP servers and the engram memory summary.
//! The parsing and the sums are `gentle_core::rail_data`; this file only
//! touches files and processes, so it runs on a background thread (never in
//! render) and [`DashboardDock`](super::DashboardDock) keeps its result for
//! [`TTL`].

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gentle_core::rail_data::mcp;
use gentle_core::rail_data::memory::{self, Memory};
use gentle_core::rail_data::own;
use gentle_core::rail_data::skill_usage::{self, Counts, Hit};
use gentle_core::rail_data::skills::{self, Skill};
use gentle_core::rail_data::usage::{self, Bucket, FileUsage, UsageReport};
use pi_rpc::file_cache::{FileCache, Stamp};
use serde_json::Value;

/// How long one reading is reused before the next render asks for another.
pub const TTL: Duration = Duration::from_secs(60);

/// `engram stats` may take a while the first time; the card shows a
/// placeholder rather than wait longer than this.
const ENGRAM_TIMEOUT: Duration = Duration::from_secs(3);

/// Skills nest at most this deep below a root (a folder with a `SKILL.md`
/// is a leaf).
const SKILL_DEPTH: usize = 6;

/// What one session log gave: its consumption buckets, its skill reads and
/// the moments it saved to memory.
type Scanned = Arc<(Vec<Bucket>, Vec<Hit>, Vec<u64>)>;

/// Process-wide: a log is read again only when its size or mtime changes.
static LOGS: FileCache<Scanned> = FileCache::new(16_384);

/// Every number of the SESSION card. `None` means "no data" (the source is
/// missing or failed): the card shows a placeholder, never a made-up value.
#[derive(Debug, Clone)]
pub struct RailData {
    /// The folder the reading was made for (decides the project's MCP file).
    pub folder: PathBuf,
    pub usage: Option<UsageReport>,
    pub memory: Option<Memory>,
    /// Servers configured in `mcp.json` (not yet probed).
    pub mcp_servers: Option<usize>,
    pub skills: Option<Counts>,
    /// `mem_save` calls this terminal's sessions made.
    pub memory_saves: u64,
    /// The checked-out branch (or short commit when detached).
    pub branch: Option<String>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// A session log this terminal opened, and when it first saw it.
#[derive(Debug, Clone)]
pub struct OwnFile {
    pub path: PathBuf,
    /// The log's folder name, the project's fallback name.
    pub folder: String,
    /// Unix seconds: what the log recorded before is not this terminal's.
    pub since: u64,
}

/// Where the logs this terminal opened are remembered.
fn own_store() -> Option<PathBuf> {
    crate::shared::data_dir::app().map(|dir| dir.join("own-sessions.json"))
}

/// Remembers a session log this terminal opened. Writes on a background
/// thread; opening the same log again changes nothing.
pub fn register_session(file: &Path) {
    // Tests drive sessions with made-up paths; they must not write the real registry.
    if cfg!(test) {
        return;
    }
    let Some(store) = own_store() else { return };
    let file = file.to_path_buf();
    std::thread::spawn(move || {
        let _ = own::register(&store, &file, now_secs());
    });
}

/// The existing logs this terminal opened. Skill reads and memory saves count
/// only these (the agent folder also holds the logs
/// of every other terminal that shares it); consumption reads them all.
pub fn own_files() -> Vec<OwnFile> {
    let Some(store) = own_store() else {
        return Vec::new();
    };
    own::load(&store)
        .into_iter()
        .filter(|o| o.file.is_file())
        .map(|o| OwnFile {
            folder: o
                .file
                .parent()
                .and_then(Path::file_name)
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: o.file,
            since: o.since,
        })
        .collect()
}

fn scan_log(own: &OwnFile) -> Scanned {
    let Some(stamp) = Stamp::of(&own.path) else {
        return Arc::default();
    };
    LOGS.get_or_insert_with(&own.path, stamp, || {
        let bytes = std::fs::read(&own.path).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        let since = own.since;
        Arc::new((
            usage::scan_lines_since(text.lines(), &own.folder, since),
            text.lines()
                .flat_map(skill_usage::scan_line)
                .filter(|h| h.ts >= since)
                .collect(),
            text.lines()
                .flat_map(memory::saves_in)
                .filter(|ts| *ts >= since)
                .collect(),
        ))
    })
}

/// Process-wide: the consumption of one log of the agent folder, read again
/// only when its size or mtime changes.
static USAGE_LOGS: FileCache<Arc<Vec<Bucket>>> = FileCache::new(16_384);

/// Every session log under `<agent>/sessions/<project folder>/`, whoever
/// opened it. The consumption rows count all of them (as the reference does):
/// `global` is every project, `proyectos` the current folder.
fn agent_logs() -> Vec<OwnFile> {
    let sessions = pi_rpc::resolve_homes().agent.join("sessions");
    let mut out = Vec::new();
    for dir in std::fs::read_dir(&sessions).into_iter().flatten().flatten() {
        let folder = dir.file_name().to_string_lossy().into_owned();
        for log in std::fs::read_dir(dir.path()).into_iter().flatten().flatten() {
            let path = log.path();
            if path.extension().is_some_and(|e| e == "jsonl") {
                out.push(OwnFile {
                    path,
                    folder: folder.clone(),
                    since: 0,
                });
            }
        }
    }
    out
}

fn scan_usage(log: &OwnFile) -> Arc<Vec<Bucket>> {
    let Some(stamp) = Stamp::of(&log.path) else {
        return Arc::default();
    };
    USAGE_LOGS.get_or_insert_with(&log.path, stamp, || {
        let bytes = std::fs::read(&log.path).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        Arc::new(usage::scan_lines_since(text.lines(), &log.folder, 0))
    })
}

/// Consumption of every log of the agent folder, one entry per log.
pub fn usage_files() -> Vec<FileUsage> {
    agent_logs()
        .iter()
        .map(|log| FileUsage {
            size: 0,
            mtime: 0,
            buckets: scan_usage(log).to_vec(),
        })
        .collect()
}

/// `SKILL.md` reads of the logs this terminal opened.
pub fn own_hits() -> Vec<Hit> {
    own_files()
        .iter()
        .flat_map(|o| scan_log(o).1.clone())
        .collect()
}

fn discover(dir: &Path, depth: usize, out: &mut Vec<Skill>) {
    let file = dir.join("SKILL.md");
    if file.is_file() {
        if let Some((name, _)) = std::fs::read_to_string(&file)
            .ok()
            .as_deref()
            .and_then(skills::parse_frontmatter)
        {
            let fallback = dir.file_name().map(|n| n.to_string_lossy().into_owned());
            out.push(Skill {
                name: if name.is_empty() {
                    fallback.unwrap_or_default()
                } else {
                    name
                },
                path: file.to_string_lossy().replace('\\', "/"),
            });
        }
        return;
    }
    if depth >= SKILL_DEPTH {
        return;
    }
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for d in dirs {
        let name = d.file_name().map(|n| n.to_string_lossy().into_owned());
        if name
            .as_deref()
            .is_some_and(|n| n == "node_modules" || n.starts_with('.'))
        {
            continue;
        }
        discover(&d, depth + 1, out);
    }
}

fn mcp_count(agent: &Path, folder: &Path) -> Option<usize> {
    let files = [agent.join("mcp.json"), folder.join(".pi").join("mcp.json")];
    let docs: Vec<Vec<mcp::Server>> = files
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .map(|t| mcp::parse_servers(&t))
        .collect();
    // No file at all is "no data"; a file with no servers is a real zero.
    (!docs.is_empty()).then(|| mcp::merge(docs).len())
}

/// Branch named by the `HEAD` of the repository holding `folder`; handles
/// linked worktrees, whose `.git` is a file pointing at the real folder.
fn git_branch(folder: &Path) -> Option<String> {
    let dot_git = folder
        .ancestors()
        .map(|d| d.join(".git"))
        .find(|g| g.exists())?;
    let git_dir = if dot_git.is_file() {
        let text = std::fs::read_to_string(&dot_git).ok()?;
        let target = PathBuf::from(text.trim().strip_prefix("gitdir:")?.trim());
        if target.is_absolute() {
            target
        } else {
            dot_git.parent()?.join(target)
        }
    } else {
        dot_git
    };
    let head = std::fs::read_to_string(git_dir.join("HEAD")).ok()?;
    let head = head.trim();
    match head.strip_prefix("ref: refs/heads/") {
        Some(branch) => Some(branch.to_string()),
        None => head.get(..7).map(str::to_string),
    }
}

/// `engram stats` through the same lookup as the rail (the PATH, then the
/// folders Gentle AI and Go install to).
fn engram_memory() -> Option<Memory> {
    let path_dirs: Vec<PathBuf> = std::env::split_paths(&pi_rpc::child_path()).collect();
    let home = dirs::home_dir();
    let local = dirs::data_local_dir();
    let known = memory::known_tool_dirs(home.as_deref(), local.as_deref());
    let tool = memory::find_tool("engram", &path_dirs, &known, Path::exists, cfg!(windows));
    let mut command = pi_rpc::command(tool);
    command.arg("stats");
    let (ok, out) = pi_rpc::output_within(&mut command, ENGRAM_TIMEOUT)?;
    ok.then(|| memory::parse_memory(&out)).flatten()
}

/// Read everything for `folder`. Blocking: call from a background thread.
pub fn load(folder: &Path) -> RailData {
    let agent = pi_rpc::resolve_homes().agent;
    let settings = read_json(&agent.join("settings.json")).unwrap_or(Value::Null);
    let rates = std::fs::read_to_string(agent.join("models-store.json"))
        .map(|t| usage::load_rates(&t))
        .unwrap_or_default();

    let files = own_files();
    let scanned: Vec<(PathBuf, Scanned)> = files
        .iter()
        .map(|o| (o.path.clone(), scan_log(o)))
        .collect();

    // Zero is a real answer here: an agent folder with no logs yet.
    let stamps = usage_files();
    let usage = Some(usage::build(
        stamps.iter(),
        &rates,
        &usage::day_of(now_secs()),
    ));
    let memory_saves = scanned.iter().map(|(_, s)| s.2.len() as u64).sum();

    let mut installed: Vec<Skill> = Vec::new();
    for (root, _) in skills::skill_roots(&settings, &agent) {
        discover(&root, 0, &mut installed);
    }
    let mut seen = std::collections::HashSet::new();
    installed.retain(|s| seen.insert(skills::normalize_key(&s.path)));
    let skills = (!installed.is_empty()).then(|| {
        let disabled = skills::disabled_dirs(&settings, &agent);
        let hits = scanned.iter().flat_map(|(_, s)| s.1.iter());
        skill_usage::counts(&installed, hits, &disabled, now_secs())
    });

    RailData {
        folder: folder.to_path_buf(),
        usage,
        memory: engram_memory(),
        mcp_servers: mcp_count(&agent, folder),
        skills,
        memory_saves,
        branch: git_branch(folder),
    }
}
