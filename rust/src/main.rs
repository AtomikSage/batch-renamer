#![windows_subsystem = "windows"]
// Batch Renamer (Rust) — массовое переименование файлов по шаблону с предпросмотром.
// Веб-интерфейс: http://localhost:5034
// Закрыли вкладку — процесс сам завершается через ~15 секунд (heartbeat).
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

const PORT: u16 = 5034;
static LAST_BEAT: AtomicU64 = AtomicU64::new(0);

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn touch() { LAST_BEAT.store(now_secs(), Ordering::SeqCst); }

struct Params {
    folder: String,
    pattern: String,
    start: i64,
    replace_from: String,
    replace_to: String,
    exts: String,
    use_date: bool,
}

struct Row { old: String, new: String, changed: bool }

// дата из unix-секунд без внешних библиотек (UTC, гражданский алгоритм)
fn date_from_unix(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    // алгоритм Говарда Хиннанта: days -> y/m/d
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let y = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02}", y, m, d)
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') { '_' } else { c })
        .collect()
}

fn make_preview(p: &Params) -> Result<Vec<Row>, String> {
    if !std::path::Path::new(&p.folder).is_dir() {
        return Err("Папка не найдена".into());
    }
    let exts: Vec<String> = p.exts.split(',')
        .map(|e| e.trim().trim_start_matches('.').to_lowercase())
        .filter(|e| !e.is_empty())
        .collect();
    let rd = std::fs::read_dir(&p.folder).map_err(|e| e.to_string())?;
    let mut names: Vec<String> = rd.flatten()
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();

    let mut rows = Vec::new();
    let mut counter = p.start;
    for fn_ in names {
        let (stem, ext) = match fn_.rfind('.') {
            Some(pos) if pos > 0 => (fn_[..pos].to_string(), fn_[pos + 1..].to_string()),
            _ => (fn_.clone(), String::new()),
        };
        if !exts.is_empty() && !exts.contains(&ext.to_lowercase()) {
            continue;
        }
        let mut new_stem = stem.clone();
        if !p.replace_from.is_empty() {
            new_stem = new_stem.replace(&p.replace_from, &p.replace_to);
        }
        let date_str = if p.use_date {
            let full = format!(r"{}\{}", p.folder.trim_end_matches('\\'), fn_);
            std::fs::metadata(&full).ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| date_from_unix(d.as_secs()))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let mut new_name = p.pattern
            .replace("{name}", &new_stem)
            .replace("{n3}", &format!("{:03}", counter))
            .replace("{n}", &counter.to_string())
            .replace("{date}", &date_str)
            .replace("{ext}", &ext);
        new_name = sanitize(&new_name);
        if !ext.is_empty() && !p.pattern.contains("{ext}")
            && !new_name.to_lowercase().ends_with(&format!(".{}", ext.to_lowercase())) {
            new_name.push('.');
            new_name.push_str(&ext);
        }
        rows.push(Row { changed: fn_ != new_name, old: fn_, new: new_name });
        counter += 1;
    }
    Ok(rows)
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

fn rows_json(rows: &[Row]) -> String {
    let arr: Vec<String> = rows.iter().take(2000).map(|r| format!(
        "{{\"old\":\"{}\",\"new\":\"{}\",\"changed\":{}}}",
        esc(&r.old), esc(&r.new), r.changed)).collect();
    format!("{{\"rows\":[{}]}}", arr.join(","))
}

fn read_request(stream: &mut TcpStream) -> (String, String, Vec<u8>) {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 8192];
    let mut headers_end = None;
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if headers_end.is_none() {
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") { headers_end = Some(pos); }
                }
                if let Some(pos) = headers_end {
                    let head = String::from_utf8_lossy(&buf[..pos]).to_string();
                    let clen: usize = head.lines()
                        .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:")
                            .and_then(|v| v.trim().parse().ok()))
                        .unwrap_or(0);
                    if buf.len() >= pos + 4 + clen {
                        let line = head.lines().next().unwrap_or("").to_string();
                        let mut p = line.split_whitespace();
                        return (p.next().unwrap_or("").into(), p.next().unwrap_or("/").into(),
                                buf[pos + 4..pos + 4 + clen].to_vec());
                    }
                }
            }
            Err(_) => break,
        }
    }
    (String::new(), String::new(), Vec::new())
}

fn send(stream: &mut TcpStream, ctype: &str, body: &[u8]) {
    let head = format!("HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\r\n",
                       ctype, body.len());
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn json_get(body: &[u8], key: &str) -> String {
    let s = String::from_utf8_lossy(body);
    let pat = format!("\"{}\":", key);
    if let Some(pos) = s.find(&pat) {
        let rest = s[pos + pat.len()..].trim_start();
        let rest = match rest.strip_prefix('"') {
            Some(r) => r,
            None => return String::new(),
        };
        let mut out = String::new();
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                if let Some(n) = chars.next() { out.push(if n == 'n' { '\n' } else { n }); }
            } else if c == '"' { break; } else { out.push(c); }
        }
        return out;
    }
    String::new()
}

fn json_i64(body: &[u8], key: &str, default: i64) -> i64 {
    let s = String::from_utf8_lossy(body);
    let pat = format!("\"{}\":", key);
    s.find(&pat).and_then(|pos| {
        s[pos + pat.len()..].trim_start()
            .chars().take_while(|c| c.is_ascii_digit() || *c == '-')
            .collect::<String>().parse().ok()
    }).unwrap_or(default)
}

fn json_bool(body: &[u8], key: &str) -> bool {
    let s = String::from_utf8_lossy(body);
    let pat = format!("\"{}\":", key);
    s.find(&pat).map(|pos| s[pos + pat.len()..].trim_start().starts_with("true")).unwrap_or(false)
}

fn parse_params(body: &[u8]) -> Params {
    Params {
        folder: json_get(body, "folder"),
        pattern: json_get(body, "pattern"),
        start: json_i64(body, "start", 1),
        replace_from: json_get(body, "replace_from"),
        replace_to: json_get(body, "replace_to"),
        exts: json_get(body, "exts"),
        use_date: json_bool(body, "use_date"),
    }
}

// Windows не даёт фоновому процессу вывести окно наперёд —
// находим окно диалога и делаем его поверх всех (TOPMOST + foreground).
fn force_dialog_topmost() {
    thread::spawn(|| {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        unsafe {
            extern "system" {
                fn FindWindowW(class: *const u16, title: *const u16) -> *mut core::ffi::c_void;
                fn SetWindowPos(hwnd: *mut core::ffi::c_void, after: isize,
                                x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
                fn SetForegroundWindow(hwnd: *mut core::ffi::c_void) -> i32;
            }
            let titles: Vec<Vec<u16>> = ["Обзор папок", "Browse For Folder",
                                         "Выберите папку для сканирования",
                                         "Выберите папку с файлами"]
                .iter()
                .map(|s| OsStr::new(s).encode_wide().chain(Some(0)).collect())
                .collect();
            for _ in 0..600 {
                for t in &titles {
                    let hwnd = FindWindowW(std::ptr::null(), t.as_ptr());
                    if !hwnd.is_null() {
                        SetWindowPos(hwnd, -1isize, 0, 0, 0, 0, 0x3);
                        SetForegroundWindow(hwnd);
                        return;
                    }
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
    });
}

fn browse_folder() -> String {
    force_dialog_topmost();
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-STA", "-Command",
        "Add-Type -AssemblyName System.Windows.Forms; \
         $f = New-Object System.Windows.Forms.Form; \
         $f.TopMost = $true; $f.Opacity = 0; $f.ShowInTaskbar = $false; \
         $f.FormBorderStyle = 'None'; $f.Show(); $f.Activate(); \
         $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
         $d.Description = 'Выберите папку с файлами'; \
         if ($d.ShowDialog($f) -eq 'OK') { $d.SelectedPath }"]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Err(_) => String::new(),
    }
}

const HTML: &str = include_str!("index.html");

fn main() {
    touch();
    #[cfg(windows)]
    unsafe {
        extern "system" {
            fn GetConsoleWindow() -> *mut core::ffi::c_void;
            fn ShowWindow(hwnd: *mut core::ffi::c_void, cmd: i32) -> i32;
        }
        let w = GetConsoleWindow();
        if !w.is_null() { ShowWindow(w, 0); }
    }
    thread::spawn(|| {
        thread::sleep(Duration::from_millis(400));
        let _ = Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &format!("http://localhost:{}", PORT)])
            .spawn();
    });
    thread::spawn(|| loop {
        thread::sleep(Duration::from_secs(3));
        if now_secs().saturating_sub(LAST_BEAT.load(Ordering::SeqCst)) > 15 {
            std::process::exit(0);
        }
    });

    let listener = TcpListener::bind(("127.0.0.1", PORT)).expect("bind");
    for stream in listener.incoming() {
        let mut stream = match stream { Ok(s) => s, Err(_) => continue };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
        thread::spawn(move || {
            let (method, path, body) = read_request(&mut stream);
            let path = path.split('?').next().unwrap_or("/").to_string();
            match (method.as_str(), path.as_str()) {
                ("GET", "/") => { touch(); send(&mut stream, "text/html; charset=utf-8", HTML.as_bytes()); }
                ("GET", "/api/heartbeat") => { touch(); send(&mut stream, "application/json", b"{\"ok\":true}"); }
                ("POST", "/api/browse") => {
                    let folder = browse_folder();
                    send(&mut stream, "application/json; charset=utf-8",
                         format!("{{\"folder\":\"{}\"}}", esc(&folder)).as_bytes());
                }
                ("POST", "/api/preview") => {
                    let p = parse_params(&body);
                    match make_preview(&p) {
                        Ok(rows) => send(&mut stream, "application/json; charset=utf-8", rows_json(&rows).as_bytes()),
                        Err(e) => send(&mut stream, "application/json; charset=utf-8",
                                       format!("{{\"error\":\"{}\"}}", esc(&e)).as_bytes()),
                    }
                }
                ("POST", "/api/apply") => {
                    let p = parse_params(&body);
                    let folder = p.folder.trim_end_matches('\\').to_string();
                    match make_preview(&p) {
                        Err(e) => send(&mut stream, "application/json; charset=utf-8",
                                       format!("{{\"error\":\"{}\"}}", esc(&e)).as_bytes()),
                        Ok(rows) => {
                            let mut done = 0usize;
                            let mut errors: Vec<String> = Vec::new();
                            let mut temp_map: Vec<(String, String)> = Vec::new();
                            for (i, r) in rows.iter().enumerate() {
                                if !r.changed { continue; }
                                let src = format!(r"{}\{}", folder, r.old);
                                let tmp = format!(r"{}\\.__renamer_{}_{}", folder, i, r.new);
                                match std::fs::rename(&src, &tmp) {
                                    Ok(_) => {
                                        temp_map.push((tmp, format!(r"{}\{}", folder, r.new)));
                                        done += 1;
                                    }
                                    Err(e) => errors.push(format!("{}: {}", r.old, e)),
                                }
                            }
                            for (tmp, dst) in temp_map {
                                if let Err(e) = std::fs::rename(&tmp, &dst) {
                                    errors.push(format!("{}: {}", dst, e));
                                }
                            }
                            let mut msg = format!("Переименовано: {}", done);
                            if !errors.is_empty() {
                                msg.push_str(&format!(", ошибок: {} ({})", errors.len(),
                                                      errors[..errors.len().min(3)].join("; ")));
                            }
                            send(&mut stream, "application/json; charset=utf-8",
                                 format!("{{\"ok\":{},\"message\":\"{}\"}}", errors.is_empty(), esc(&msg)).as_bytes());
                        }
                    }
                }
                _ => { let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n"); }
            }
        });
    }
}
