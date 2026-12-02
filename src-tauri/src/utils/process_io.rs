//! 外部子进程执行工具：带超时，超时即杀进程。
//!
//! 背景：`adb` / `ffmpeg` 在设备异常或输入损坏时会长时间挂住。
//! 旧实现（`Command::output()` / `wait_with_output()`）超时后只是"不再等待"，
//! 子进程仍在后台跑，反复触发会累积成一批孤儿进程（adb 尤甚，还会锁住安装目录）。
//!
//! 用法：构造好 `Command`（含参数与 `suppress_console_window` / `hide_console`），
//! 交给 [`run_captured_timeout`]，它负责 spawn、读管道、超时 kill 与回收。

use std::io::Read;
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// 子进程输出（stdout/stderr 已按 UTF-8 宽松解码）。
pub struct CapturedOutput {
    pub status: ExitStatus,
    pub stdout: String,
    pub stderr: String,
}

impl CapturedOutput {
    pub fn success(&self) -> bool {
        self.status.success()
    }

    pub fn stderr_trimmed(&self) -> &str {
        self.stderr.trim()
    }
}

/// 运行命令并捕获输出；超过 `timeout` 直接 kill 子进程后返回错误。
///
/// 调用方传入的 `Command` 的 stdin/stdout/stderr 会被强制覆写为
/// `null` / `piped` / `piped`——这两个命令（adb、ffmpeg）的交互输入我们不使用。
pub fn run_captured_timeout(mut cmd: Command, timeout: Duration) -> Result<CapturedOutput, String> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动进程失败: {}", e))?;

    let mut stdout_reader = child.stdout.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });
    let mut stderr_reader = child.stderr.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    // 管道随进程结束关闭，读线程会自行退出；join 一下避免线程句柄泄漏
                    if let Some(h) = stdout_reader.take() {
                        let _ = h.join();
                    }
                    if let Some(h) = stderr_reader.take() {
                        let _ = h.join();
                    }
                    return Err(format!("执行超时（{} 秒）已终止进程", timeout.as_secs()));
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("等待进程失败: {}", e));
            }
        }
    };

    let stdout = stdout_reader
        .take()
        .map(|h| h.join().unwrap_or_default())
        .unwrap_or_default();
    let stderr = stderr_reader
        .take()
        .map(|h| h.join().unwrap_or_default())
        .unwrap_or_default();

    Ok(CapturedOutput {
        status,
        stdout: String::from_utf8_lossy(&stdout).to_string(),
        stderr: String::from_utf8_lossy(&stderr).to_string(),
    })
}
