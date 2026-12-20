use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};
use tiny_http::{Header, Response, Server, StatusCode};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CourseBackend {
    #[serde(rename = "type")]
    pub backend_type: String, // "none" | "node"
    pub entry: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CourseManifest {
    pub id: String,
    pub name: String,
    pub subject: String,
    pub grade: Option<String>,
    pub version: String,
    pub description: String,
    pub icon: Option<String>,
    pub accent_color: Option<String>,
    pub entry: Option<String>,
    pub backend: Option<CourseBackend>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CourseInfo {
    pub id: String,
    pub name: String,
    pub subject: String,
    pub grade: String,
    pub version: String,
    pub description: String,
    pub icon: String,
    pub accent_color: String,
    pub entry: String,
    pub has_backend: bool,
    pub backend_type: String,
    pub source: String, // "builtin" | "portable" | "external"
    pub dir_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub url: String,
    pub mode: String, // "static" | "node-backend" | "static-fallback"
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteAppUpdate {
    pub version: String,
    pub notes: Option<String>,
    pub windows_url: Option<String>,
    pub macos_url: Option<String>,
    pub macos_intel_url: Option<String>,
    pub linux_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteCourseItem {
    pub id: String,
    pub name: String,
    pub subject: String,
    pub version: String,
    pub description: Option<String>,
    pub download_url: String,
    pub changelog: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteManifest {
    pub app: Option<RemoteAppUpdate>,
    pub courses: Option<Vec<RemoteCourseItem>>,
    pub course_manifest_urls: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_app_version: String,
    pub platform: String,
    pub app_update_available: bool,
    pub recommended_app_url: Option<String>,
    pub remote_app: Option<RemoteAppUpdate>,
    pub remote_courses: Vec<RemoteCourseStatus>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteCourseStatus {
    pub id: String,
    pub name: String,
    pub subject: String,
    pub local_version: Option<String>,
    pub remote_version: String,
    pub status: String, // "new" | "update" | "latest"
    pub download_url: String,
    pub changelog: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CourseDownloadProgress {
    pub course_id: String,
    pub course_name: String,
    pub phase: String, // "downloading" | "extracting" | "done" | "error"
    pub downloaded: u64,
    pub total: u64,
    pub percent: u8,
}

fn default_true() -> bool {
    true
}

const DEFAULT_MANIFEST_URL: &str =
    "https://gitee.com/ZaneGitHome/study-hub-releases/releases/download/latest/manifest.json";
const LEGACY_MANIFEST_URL: &str =
    "https://gitee.com/ZaneGitHome/study-hub/releases/download/latest/manifest.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HubConfig {
    pub gitee_manifest_url: String,
    #[serde(default = "default_true")]
    pub auto_update_courses: bool,
}

impl Default for HubConfig {
    fn default() -> Self {
        Self {
            gitee_manifest_url: DEFAULT_MANIFEST_URL.to_string(),
            auto_update_courses: true,
        }
    }
}

struct RunningBackend {
    port: u16,
    child: Child,
}

pub struct HubState {
    static_port: u16,
    course_dirs: Arc<Mutex<HashMap<String, PathBuf>>>,
    backends: Mutex<HashMap<String, RunningBackend>>,
}

fn find_free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .unwrap_or(18888)
}

fn external_courses_dir(app: &AppHandle) -> PathBuf {
    let base = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("study-hub"));
    let dir = base.join("courses");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn config_file_path(app: &AppHandle) -> PathBuf {
    let base = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("study-hub"));
    let _ = fs::create_dir_all(&base);
    base.join("hub-config.json")
}

fn portable_courses_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("courses")))
        .filter(|d| d.exists())
}

fn builtin_courses_dirs(app: &AppHandle) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(res) = app.path().resource_dir() {
        let p1 = res.join("bundled-courses");
        if p1.exists() {
            dirs.push(p1);
        }
        let p2 = res.join("_up_").join("bundled-courses");
        if p2.exists() {
            dirs.push(p2);
        }
    }
    // Dev fallback: ../bundled-courses relative to Cargo manifest / cwd
    if let Ok(cwd) = std::env::current_dir() {
        for cand in [
            cwd.join("bundled-courses"),
            cwd.join("..").join("bundled-courses"),
        ] {
            if cand.exists() && !dirs.contains(&cand) {
                dirs.push(cand);
            }
        }
    }
    dirs
}

fn scan_dir_into(
    dir: &Path,
    source_label: &str,
    map: &mut HashMap<String, (CourseInfo, PathBuf)>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let manifest_path = path.join("course.json");
        if !manifest_path.exists() {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(m) = serde_json::from_str::<CourseManifest>(&raw) else {
            continue;
        };
        let backend_type = m
            .backend
            .as_ref()
            .map(|b| b.backend_type.clone())
            .unwrap_or_else(|| "none".to_string());
        let has_backend = backend_type != "none";
        let info = CourseInfo {
            id: m.id.clone(),
            name: m.name,
            subject: m.subject,
            grade: m.grade.unwrap_or_else(|| "初中全学段".to_string()),
            version: m.version,
            description: m.description,
            icon: m.icon.unwrap_or_else(|| "📘".to_string()),
            accent_color: m.accent_color.unwrap_or_else(|| "#0284c7".to_string()),
            entry: m.entry.unwrap_or_else(|| "index.html".to_string()),
            has_backend,
            backend_type,
            source: source_label.to_string(),
            dir_path: path.to_string_lossy().to_string(),
        };
        map.insert(m.id, (info, path));
    }
}

fn discover_courses(app: &AppHandle, state: &HubState) -> Vec<CourseInfo> {
    let mut merged: HashMap<String, (CourseInfo, PathBuf)> = HashMap::new();
    for bdir in builtin_courses_dirs(app) {
        scan_dir_into(&bdir, "builtin", &mut merged);
    }
    if let Some(pdir) = portable_courses_dir() {
        scan_dir_into(&pdir, "portable", &mut merged);
    }
    let edir = external_courses_dir(app);
    scan_dir_into(&edir, "external", &mut merged);

    if let Ok(mut guard) = state.course_dirs.lock() {
        guard.clear();
        for (id, (_, path)) in &merged {
            guard.insert(id.clone(), path.clone());
        }
    }

    let mut list: Vec<CourseInfo> = merged.into_values().map(|(info, _)| info).collect();
    // Sort: physics first, english second, chemistry third, then alphabetical
    let priority = |id: &str| match id {
        "physics" => 0,
        "english" => 1,
        "chemistry" => 2,
        _ => 10,
    };
    list.sort_by(|a, b| priority(&a.id).cmp(&priority(&b.id)).then(a.id.cmp(&b.id)));
    list
}

fn version_is_newer(remote: &str, local: &str) -> bool {
    let parse = |s: &str| -> Vec<u32> {
        s.trim_start_matches('v')
            .split('.')
            .filter_map(|p| p.parse::<u32>().ok())
            .collect()
    };
    let r = parse(remote);
    let l = parse(local);
    let len = r.len().max(l.len());
    for i in 0..len {
        let rv = *r.get(i).unwrap_or(&0);
        let lv = *l.get(i).unwrap_or(&0);
        if rv != lv {
            return rv > lv;
        }
    }
    false
}

fn start_static_server(port: u16, course_dirs: Arc<Mutex<HashMap<String, PathBuf>>>) {
    thread::spawn(move || {
        let Ok(server) = Server::http(format!("127.0.0.1:{}", port)) else {
            return;
        };
        for request in server.incoming_requests() {
            let raw_url = request.url().split('?').next().unwrap_or("/");
            let decoded = raw_url.trim_start_matches('/');
            let mut parts = decoded.splitn(3, '/');
            let prefix = parts.next().unwrap_or("");
            let course_id = parts.next().unwrap_or("");
            let rel_path = parts.next().unwrap_or("");

            if prefix != "courses" || course_id.is_empty() {
                let _ = request.respond(Response::from_string("Not Found").with_status_code(404));
                continue;
            }

            let base_dir = {
                let guard = course_dirs.lock().ok();
                guard.and_then(|m| m.get(course_id).cloned())
            };
            let Some(base_dir) = base_dir else {
                let _ = request.respond(Response::from_string("Course Not Found").with_status_code(404));
                continue;
            };

            let target_rel = if rel_path.is_empty() {
                "index.html"
            } else {
                rel_path
            };
            let candidate = base_dir.join(target_rel);
            let Ok(canon_base) = fs::canonicalize(&base_dir) else {
                let _ = request.respond(Response::from_string("Server Error").with_status_code(500));
                continue;
            };
            let final_path = match fs::canonicalize(&candidate) {
                Ok(p) if p.starts_with(&canon_base) && p.is_file() => p,
                _ => {
                    // SPA fallback to index.html for routes without extension
                    if !target_rel.contains('.') {
                        let fallback = base_dir.join("index.html");
                        if fallback.is_file() {
                            fallback
                        } else {
                            let _ = request.respond(Response::from_string("Not Found").with_status_code(404));
                            continue;
                        }
                    } else {
                        let _ = request.respond(Response::from_string("Not Found").with_status_code(404));
                        continue;
                    }
                }
            };

            let mime = mime_guess::from_path(&final_path)
                .first_or_octet_stream()
                .essence_str()
                .to_string();

            let Ok(mut file) = File::open(&final_path) else {
                let _ = request.respond(Response::from_string("Read Error").with_status_code(500));
                continue;
            };
            let total_len = file.metadata().map(|m| m.len()).unwrap_or(0);

            // Check Range header (essential for HTML5 MP3 audio streaming & seeking!)
            let range_hdr = request
                .headers()
                .iter()
                .find(|h| h.field.equiv("Range"))
                .map(|h| h.value.as_str().to_string());

            if let Some(range_val) = range_hdr {
                if let Some(spec) = range_val.strip_prefix("bytes=") {
                    let mut bounds = spec.split('-');
                    let start: u64 = bounds.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                    let end: u64 = bounds
                        .next()
                        .and_then(|s| if s.is_empty() { None } else { s.parse().ok() })
                        .unwrap_or_else(|| total_len.saturating_sub(1))
                        .min(total_len.saturating_sub(1));

                    if start <= end && total_len > 0 {
                        let chunk_len = (end - start + 1) as usize;
                        let mut buf = vec![0u8; chunk_len];
                        if file.seek(SeekFrom::Start(start)).is_ok()
                            && file.read_exact(&mut buf).is_ok()
                        {
                            let mut resp = Response::from_data(buf)
                                .with_status_code(StatusCode(206));
                            if let Ok(h) = Header::from_bytes("Content-Type", mime.as_bytes()) {
                                resp.add_header(h);
                            }
                            if let Ok(h) = Header::from_bytes("Accept-Ranges", b"bytes") {
                                resp.add_header(h);
                            }
                            let cr = format!("bytes {}-{}/{}", start, end, total_len);
                            if let Ok(h) = Header::from_bytes("Content-Range", cr.as_bytes()) {
                                resp.add_header(h);
                            }
                            let _ = request.respond(resp);
                            continue;
                        }
                    }
                }
            }

            let mut resp = Response::from_file(file);
            if let Ok(h) = Header::from_bytes("Content-Type", mime.as_bytes()) {
                resp.add_header(h);
            }
            if let Ok(h) = Header::from_bytes("Accept-Ranges", b"bytes") {
                resp.add_header(h);
            }
            let _ = request.respond(resp);
        }
    });
}

fn extract_course_zip_bytes(bytes: &[u8], dest_root: &Path) -> Result<String, String> {
    let reader = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader).map_err(|e| format!("无法读取 ZIP 压缩包: {}", e))?;

    // Locate course.json inside zip (either at root or inside 1 top-level folder)
    // Use entry index so Windows backslash zip entries work cleanly on macOS/Linux.
    let mut manifest_entry_index: Option<usize> = None;
    let mut prefix_to_strip = String::new();
    for i in 0..archive.len() {
        let f = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().replace('\\', "/");
        if name == "course.json" {
            manifest_entry_index = Some(i);
            prefix_to_strip.clear();
            break;
        }
        if name.ends_with("/course.json") && name.matches('/').count() == 1 {
            prefix_to_strip = name.trim_end_matches("course.json").to_string();
            manifest_entry_index = Some(i);
            break;
        }
    }

    let manifest_idx = manifest_entry_index
        .ok_or_else(|| "压缩包内未找到 course.json 课程描述文件！请按课程包规范打包。".to_string())?;

    let manifest: CourseManifest = {
        let mut mf = archive.by_index(manifest_idx).map_err(|e| e.to_string())?;
        let mut s = String::new();
        mf.read_to_string(&mut s).map_err(|e| e.to_string())?;
        serde_json::from_str(&s).map_err(|e| format!("course.json 格式无效: {}", e))?
    };

    if manifest.id.is_empty()
        || !manifest
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("course.json 中的 id 只能包含英文字母、数字、短横线或下划线".to_string());
    }

    let target_dir = dest_root.join(&manifest.id);
    let staging_dir = dest_root.join(format!(".staging-{}", manifest.id));
    if staging_dir.exists() {
        let _ = fs::remove_dir_all(&staging_dir);
    }
    fs::create_dir_all(&staging_dir).map_err(|e| e.to_string())?;

    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        let raw_name = file.name().replace('\\', "/");
        let rel = if !prefix_to_strip.is_empty() {
            match raw_name.strip_prefix(&prefix_to_strip) {
                Some(r) => r,
                None => continue,
            }
        } else {
            raw_name.as_str()
        };
        if rel.is_empty() || rel.contains("..") {
            continue;
        }
        let out_path = staging_dir.join(rel);
        if file.is_dir() || raw_name.ends_with('/') {
            fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = File::create(&out_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut file, &mut out).map_err(|e| e.to_string())?;
        }
    }

    // Preserve user data/ folder for Node-backed courses like English when updating!
    let existing_data = target_dir.join("data");
    let backup_data = dest_root.join(format!(".backup-data-{}", manifest.id));
    if existing_data.exists() {
        if backup_data.exists() {
            let _ = fs::remove_dir_all(&backup_data);
        }
        let _ = fs::rename(&existing_data, &backup_data);
    }

    if target_dir.exists() {
        let _ = fs::remove_dir_all(&target_dir);
    }
    fs::rename(&staging_dir, &target_dir).map_err(|e| format!("安装课程包失败: {}", e))?;

    if backup_data.exists() {
        let new_data = target_dir.join("data");
        if new_data.exists() {
            let _ = fs::remove_dir_all(&new_data);
        }
        let _ = fs::rename(&backup_data, &new_data);
    }

    Ok(format!("{} (v{})", manifest.name, manifest.version))
}

#[tauri::command]
fn list_courses(app: AppHandle, state: State<'_, HubState>) -> Vec<CourseInfo> {
    discover_courses(&app, &state)
}

#[tauri::command]
fn launch_course(
    app: AppHandle,
    state: State<'_, HubState>,
    course_id: String,
) -> Result<LaunchResult, String> {
    let courses = discover_courses(&app, &state);
    let course = courses
        .into_iter()
        .find(|c| c.id == course_id)
        .ok_or_else(|| format!("未找到课程: {}", course_id))?;

    let static_url = format!(
        "http://127.0.0.1:{}/courses/{}/{}",
        state.static_port, course.id, course.entry
    );

    if !course.has_backend {
        return Ok(LaunchResult {
            url: static_url,
            mode: "static".to_string(),
            notice: None,
        });
    }

    // Check if backend already running
    if let Ok(mut guard) = state.backends.lock() {
        if let Some(rb) = guard.get_mut(&course.id) {
            if rb.child.try_wait().ok().flatten().is_none() {
                return Ok(LaunchResult {
                    url: format!("http://127.0.0.1:{}/", rb.port),
                    mode: "node-backend".to_string(),
                    notice: None,
                });
            }
            guard.remove(&course.id);
        }
    }

    // Read backend entry from course.json
    let course_path = PathBuf::from(&course.dir_path);
    let manifest_raw = fs::read_to_string(course_path.join("course.json")).unwrap_or_default();
    let manifest: Option<CourseManifest> = serde_json::from_str(&manifest_raw).ok();
    let entry_script = manifest
        .and_then(|m| m.backend)
        .and_then(|b| b.entry)
        .unwrap_or_else(|| "server.js".to_string());

    let port = find_free_port();
    let mut cmd = Command::new("node");
    cmd.arg(&entry_script)
        .current_dir(&course_path)
        .env("PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    match cmd.spawn() {
        Ok(mut child) => {
            // Wait up to 3.5s for TCP port to open
            let deadline = Instant::now() + Duration::from_millis(3500);
            let mut ready = false;
            while Instant::now() < deadline {
                if TcpStream::connect(("127.0.0.1", port)).is_ok() {
                    ready = true;
                    break;
                }
                if child.try_wait().ok().flatten().is_some() {
                    break;
                }
                thread::sleep(Duration::from_millis(120));
            }
            if ready {
                if let Ok(mut guard) = state.backends.lock() {
                    guard.insert(course.id.clone(), RunningBackend { port, child });
                }
                Ok(LaunchResult {
                    url: format!("http://127.0.0.1:{}/", port),
                    mode: "node-backend".to_string(),
                    notice: None,
                })
            } else {
                let _ = child.kill();
                Ok(LaunchResult {
                    url: static_url,
                    mode: "static-fallback".to_string(),
                    notice: Some("未检测到 Node.js 22.5+ 后台环境，已自动切换为纯离线前端模式运行（进度保存在本机浏览器缓存中）。".to_string()),
                })
            }
        }
        Err(_) => Ok(LaunchResult {
            url: static_url,
            mode: "static-fallback".to_string(),
            notice: Some("本机未安装 Node.js，已自动以纯离线前端模式打开该学科（如需 SQLite 后台记录，安装 Node.js 22.5+ 即可自动启用）。".to_string()),
        }),
    }
}

#[tauri::command]
fn import_course_zip(
    app: AppHandle,
    state: State<'_, HubState>,
    zip_path: String,
) -> Result<String, String> {
    let bytes = fs::read(&zip_path).map_err(|e| format!("读取文件失败: {}", e))?;
    let dest = external_courses_dir(&app);
    // Stop any running backend before updating
    if let Ok(mut guard) = state.backends.lock() {
        for (_, mut rb) in guard.drain() {
            let _ = rb.child.kill();
        }
    }
    let msg = extract_course_zip_bytes(&bytes, &dest)?;
    let _ = discover_courses(&app, &state);
    Ok(msg)
}

#[tauri::command]
fn get_hub_config(app: AppHandle) -> HubConfig {
    let p = config_file_path(&app);
    let mut cfg: HubConfig = fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if cfg.gitee_manifest_url.trim().is_empty()
        || cfg.gitee_manifest_url.trim() == LEGACY_MANIFEST_URL
    {
        cfg.gitee_manifest_url = DEFAULT_MANIFEST_URL.to_string();
        if let Ok(data) = serde_json::to_string_pretty(&cfg) {
            let _ = fs::write(&p, data);
        }
    }
    cfg
}

#[tauri::command]
fn save_hub_config(app: AppHandle, config: HubConfig) -> Result<(), String> {
    let p = config_file_path(&app);
    let data = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    fs::write(p, data).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_external_courses_dir(app: AppHandle) -> String {
    external_courses_dir(&app).to_string_lossy().to_string()
}

#[tauri::command]
fn open_external_courses_dir(app: AppHandle) -> Result<(), String> {
    let dir = external_courses_dir(&app);
    open::that(&dir).map_err(|e| format!("无法打开目录: {}", e))
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("仅支持打开 http/https 链接".to_string());
    }
    open::that(&url).map_err(|e| format!("无法打开链接: {}", e))
}

fn current_platform_key() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", _) => "windows",
        ("macos", "aarch64") => "macos-arm64",
        ("macos", _) => "macos-x64",
        ("linux", _) => "linux",
        _ => std::env::consts::OS,
    }
}

fn pick_recommended_app_url(app: &RemoteAppUpdate, platform: &str) -> Option<String> {
    match platform {
        "windows" => app.windows_url.clone(),
        "macos-arm64" => app.macos_url.clone().or_else(|| app.macos_intel_url.clone()),
        "macos-x64" => app.macos_intel_url.clone().or_else(|| app.macos_url.clone()),
        "linux" => app.linux_url.clone(),
        _ => app
            .windows_url
            .clone()
            .or_else(|| app.macos_url.clone())
            .or_else(|| app.linux_url.clone()),
    }
}

fn fetch_course_sub_manifest(
    client: &reqwest::blocking::Client,
    url: &str,
) -> Vec<RemoteCourseItem> {
    let Ok(resp) = client.get(url).send() else {
        return Vec::new();
    };
    let Ok(ok_resp) = resp.error_for_status() else {
        return Vec::new();
    };
    let Ok(text) = ok_resp.text() else {
        return Vec::new();
    };
    if let Ok(single) = serde_json::from_str::<RemoteCourseItem>(&text) {
        return vec![single];
    }
    if let Ok(manifest) = serde_json::from_str::<RemoteManifest>(&text) {
        return manifest.courses.unwrap_or_default();
    }
    Vec::new()
}

#[tauri::command]
async fn check_gitee_updates(
    app: AppHandle,
    state: State<'_, HubState>,
    manifest_url: String,
) -> Result<UpdateCheckResult, String> {
    if !manifest_url.starts_with("https://") && !manifest_url.starts_with("http://") {
        return Err("请输入有效的 Gitee manifest.json 链接（以 https:// 开头）".to_string());
    }

    let current_app_version = app.package_info().version.to_string();
    let local_courses = discover_courses(&app, &state);
    let local_map: HashMap<String, String> = local_courses
        .into_iter()
        .map(|c| (c.id, c.version))
        .collect();

    tauri::async_runtime::spawn_blocking(move || {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(15))
            .user_agent("StudyHub-Updater/1.0")
            .build()
            .map_err(|e| e.to_string())?;

        let remote: RemoteManifest = client
            .get(&manifest_url)
            .send()
            .map_err(|e| format!("连接 Gitee 失败: {}", e))?
            .error_for_status()
            .map_err(|e| format!("获取更新清单失败: {}", e))?
            .json()
            .map_err(|e| format!("manifest.json 解析失败: {}", e))?;

        let platform = current_platform_key().to_string();
        let app_update_available = remote
            .app
            .as_ref()
            .map(|a| version_is_newer(&a.version, &current_app_version))
            .unwrap_or(false);
        let recommended_app_url = remote
            .app
            .as_ref()
            .and_then(|a| pick_recommended_app_url(a, &platform));

        // Merge courses from main manifest + independent subject repository manifests
        let mut merged_courses: HashMap<String, RemoteCourseItem> = HashMap::new();
        for rc in remote.courses.unwrap_or_default() {
            merged_courses.insert(rc.id.clone(), rc);
        }
        for sub_url in remote.course_manifest_urls.unwrap_or_default() {
            if !sub_url.starts_with("https://") && !sub_url.starts_with("http://") {
                continue;
            }
            for rc in fetch_course_sub_manifest(&client, &sub_url) {
                let replace = match merged_courses.get(&rc.id) {
                    None => true,
                    Some(existing) => !version_is_newer(&existing.version, &rc.version),
                };
                if replace {
                    merged_courses.insert(rc.id.clone(), rc);
                }
            }
        }

        let mut remote_courses: Vec<RemoteCourseStatus> = merged_courses
            .into_values()
            .map(|rc| {
                let local_v = local_map.get(&rc.id).cloned();
                let status = match &local_v {
                    None => "new".to_string(),
                    Some(lv) if version_is_newer(&rc.version, lv) => "update".to_string(),
                    _ => "latest".to_string(),
                };
                RemoteCourseStatus {
                    id: rc.id,
                    name: rc.name,
                    subject: rc.subject,
                    local_version: local_v,
                    remote_version: rc.version,
                    status,
                    download_url: rc.download_url,
                    changelog: rc.changelog.unwrap_or_default(),
                }
            })
            .collect();

        remote_courses.sort_by(|a, b| {
            let rank = |id: &str| match id {
                "physics" => 0,
                "english" => 1,
                "chemistry" => 2,
                _ => 10,
            };
            rank(&a.id).cmp(&rank(&b.id)).then(a.id.cmp(&b.id))
        });

        Ok(UpdateCheckResult {
            current_app_version,
            platform,
            app_update_available,
            recommended_app_url,
            remote_app: remote.app,
            remote_courses,
        })
    })
    .await
    .map_err(|e| format!("检查更新任务异常: {}", e))?
}

#[tauri::command]
async fn install_remote_course(
    app: AppHandle,
    state: State<'_, HubState>,
    download_url: String,
    course_id: Option<String>,
    course_name: Option<String>,
) -> Result<String, String> {
    if !download_url.starts_with("https://") && !download_url.starts_with("http://") {
        return Err("无效的下载地址".to_string());
    }

    let cid = course_id.unwrap_or_default();
    let cname = course_name.unwrap_or_else(|| "课程资源包".to_string());
    let app_dl = app.clone();
    let cid_dl = cid.clone();
    let cname_dl = cname.clone();

    let emit_progress = |app_h: &AppHandle, id: &str, name: &str, phase: &str, dl: u64, total: u64| {
        let pct = if total > 0 {
            ((dl.saturating_mul(100)) / total).min(100) as u8
        } else {
            0
        };
        let _ = app_h.emit(
            "course-download-progress",
            CourseDownloadProgress {
                course_id: id.to_string(),
                course_name: name.to_string(),
                phase: phase.to_string(),
                downloaded: dl,
                total,
                percent: pct,
            },
        );
    };

    let bytes = tauri::async_runtime::spawn_blocking(move || -> Result<Vec<u8>, String> {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(300))
            .user_agent("StudyHub-Updater/1.0")
            .build()
            .map_err(|e| e.to_string())?;

        let mut resp = client
            .get(&download_url)
            .send()
            .map_err(|e| format!("下载课程包失败: {}", e))?
            .error_for_status()
            .map_err(|e| format!("下载返回错误: {}", e))?;

        let total = resp.content_length().unwrap_or(0);
        let mut buf: Vec<u8> = if total > 0 && total < 500 * 1024 * 1024 {
            Vec::with_capacity(total as usize)
        } else {
            Vec::new()
        };

        let mut chunk = vec![0u8; 64 * 1024];
        let mut downloaded: u64 = 0;
        let mut last_emit = Instant::now() - Duration::from_secs(1);

        loop {
            let n = resp
                .read(&mut chunk)
                .map_err(|e| format!("读取下载内容失败: {}", e))?;
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            downloaded += n as u64;
            if last_emit.elapsed() >= Duration::from_millis(120) {
                emit_progress(&app_dl, &cid_dl, &cname_dl, "downloading", downloaded, total);
                last_emit = Instant::now();
            }
        }

        let final_total = total.max(downloaded);
        emit_progress(&app_dl, &cid_dl, &cname_dl, "extracting", downloaded, final_total);
        Ok(buf)
    })
    .await
    .map_err(|e| format!("下载任务异常: {}", e))??;

    // Stop any running backend before updating
    if let Ok(mut guard) = state.backends.lock() {
        for (_, mut rb) in guard.drain() {
            let _ = rb.child.kill();
        }
    }

    let dest = external_courses_dir(&app);
    let msg = tauri::async_runtime::spawn_blocking(move || extract_course_zip_bytes(&bytes, &dest))
        .await
        .map_err(|e| format!("解压任务异常: {}", e))??;
    let _ = discover_courses(&app, &state);
    let _ = app.emit(
        "course-download-progress",
        CourseDownloadProgress {
            course_id: cid,
            course_name: cname,
            phase: "done".to_string(),
            downloaded: 100,
            total: 100,
            percent: 100,
        },
    );
    Ok(msg)
}

pub fn run() {
    let static_port = find_free_port();
    let course_dirs = Arc::new(Mutex::new(HashMap::new()));
    start_static_server(static_port, Arc::clone(&course_dirs));

    let hub_state = HubState {
        static_port,
        course_dirs,
        backends: Mutex::new(HashMap::new()),
    };

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(hub_state)
        .invoke_handler(tauri::generate_handler![
            list_courses,
            launch_course,
            import_course_zip,
            get_hub_config,
            save_hub_config,
            get_external_courses_dir,
            open_external_courses_dir,
            open_external_url,
            check_gitee_updates,
            install_remote_course,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Study Hub");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<HubState>() {
                if let Ok(mut guard) = state.backends.lock() {
                    for (_, mut rb) in guard.drain() {
                        let _ = rb.child.kill();
                    }
                }
            }
        }
    });
}
