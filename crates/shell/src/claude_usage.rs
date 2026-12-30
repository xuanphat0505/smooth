//! Asks the Claude Code on this PC how much of the plan is used, so that nobody has to keep a terminal open.
//! The program signs in by itself: Smooth never sees its token.
use smooth_core::usage::{self, Plan};
use smooth_platform::util::{self, data_dir};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

const ASK_EVERY: Duration = Duration::from_secs(290);
const GIVE_UP_AFTER: Duration = Duration::from_secs(30);
// Chế độ an toàn bỏ qua hook, plugin và MCP của người dùng nên lệnh chạy nhanh và không gây tác dụng phụ.
const ARGS: [&str; 8] = ["-p", "/usage", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--safe-mode", "--strict-mcp-config"];

// Trả về hạn mức mới nhất, chỉ hỏi lại Claude Code khi số cũ đã quá hạn.
// Nếu lần hỏi mới thất bại thì giữ nguyên số đọc được trước đó.
pub fn plan() -> Option<Plan> {
    static KEPT: Mutex<Option<(Instant, Option<Plan>)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    if let Some((_, plan)) = kept.as_ref().filter(|k| k.0.elapsed() < ASK_EVERY) {
        return plan.clone();
    }
    let fresh = ask().and_then(|text| usage::claude_usage(&text, util::now()));
    let plan = fresh.or_else(|| kept.as_ref().and_then(|k| k.1.clone()));
    *kept = Some((Instant::now(), plan.clone()));
    plan
}

// Tìm chương trình Claude Code, ưu tiên bản cài riêng rồi đến bản đi kèm extension VS Code.
fn program() -> Option<PathBuf> {
    let installed = PathBuf::from(std::env::var_os("USERPROFILE")?).join(r".local\bin\claude.exe");
    if installed.is_file() {
        return Some(installed);
    }
    in_extension(r"resources\native-binary\claude.exe")
}

// Tìm một tệp trong extension Claude Code, lấy bản mới nhất khi có nhiều phiên bản cùng tồn tại.
fn in_extension(file: &str) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
    let extensions = std::fs::read_dir(home.join(r".vscode\extensions")).ok()?;
    let found = extensions.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("anthropic.claude-code-")).map(|e| e.path().join(file));
    found.filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p))).max_by_key(|p| p.0).map(|p| p.1)
}

// Đường dẫn logo Claude có sẵn trong extension, chỉ tìm một lần vì được gọi mỗi khi vẽ lại.
pub fn logo() -> Option<&'static str> {
    static FOUND: OnceLock<Option<String>> = OnceLock::new();
    FOUND.get_or_init(|| in_extension(r"resources\claude-logo.png").map(|p| p.to_string_lossy().into_owned())).as_deref()
}

// Chạy lệnh /usage ở chế độ ẩn và lấy toàn bộ kết quả, tắt tiến trình nếu chờ quá lâu.
fn ask() -> Option<String> {
    let mut command = Command::new(program()?);
    command.args(ARGS).current_dir(data_dir()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
    let mut output = child.stdout.take()?;
    let (send, receive) = channel();
    // Đọc song song để tiến trình không bị kẹt khi bộ đệm đầu ra đầy.
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = output.read_to_string(&mut text);
        let _ = send.send(text);
    });
    let text = receive.recv_timeout(GIVE_UP_AFTER).ok();
    let _ = child.kill();
    let _ = child.wait();
    text
}
