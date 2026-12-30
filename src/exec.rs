//! 명령 하나를 깨끗한 환경에서 실행하고 시간과 메모리를 측정한다.

use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

static INTERRUPTED: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(_: libc::c_int) {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

// 신호에 바로 죽으면 작업 폴더가 남고, 실행하던 명령도 계속 실행된다.
pub fn catch_signals() {
    let handler = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        unsafe { libc::signal(signal, handler) };
    }
}

pub fn interrupted() -> bool {
    INTERRUPTED.load(Ordering::SeqCst)
}

pub struct Outcome {
    pub exit_code: i32,
    pub timed_out: bool,
    pub wall_ms: f64,
    pub cpu_ms: f64,
    pub peak_memory_bytes: u64,
}

pub fn run(
    command: &str,
    cwd: &Path,
    env: &[(String, String)],
    stdout: &Path,
    stderr: &Path,
    timeout: Duration,
) -> Result<Outcome, String> {
    if interrupted() {
        return Err("중단됐습니다.".into());
    }
    let create = |path: &Path| File::create(path).map_err(|e| crate::files::text_error(path, e));
    let (out, err) = (create(stdout)?, create(stderr)?);
    let start = Instant::now();
    let child = Command::new("bash")
        .args(["-c", command])
        .current_dir(cwd)
        .env_clear()
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        .process_group(0)
        .spawn()
        .map_err(|e| format!("bash를 실행하지 못했습니다: {e}"))?;
    let pid = child.id() as libc::pid_t;

    let (done, waiting) = mpsc::channel::<()>();
    let watcher = std::thread::spawn(move || {
        loop {
            match waiting.recv_timeout(
                Duration::from_millis(20).min(timeout.saturating_sub(start.elapsed())),
            ) {
                Err(RecvTimeoutError::Timeout) => {
                    let late = start.elapsed() >= timeout;
                    if late || interrupted() {
                        unsafe { libc::kill(-pid, libc::SIGKILL) };
                        return late;
                    }
                }
                _ => return false,
            }
        }
    });

    // 먼저 거두지 않고 끝나기만 기다린다. 시간 제한을 감시하는 스레드가 끝나기 전에 거두면 재사용된 pid를 죽일 수 있다.
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    while unsafe {
        libc::waitid(libc::P_PID, pid as libc::id_t, &mut info, libc::WEXITED | libc::WNOWAIT)
    } != 0
    {
        if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            break;
        }
    }
    drop(done);
    let timed_out = watcher.join().unwrap_or(true);
    unsafe { libc::kill(-pid, libc::SIGKILL) };

    let mut status = 0;
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    if unsafe { libc::wait4(pid, &mut status, 0, &mut usage) } != pid {
        return Err(format!("wait4 실패: {}", std::io::Error::last_os_error()));
    }
    let wall_ms = start.elapsed().as_secs_f64() * 1000.0;
    if interrupted() {
        return Err("중단됐습니다.".into());
    }
    let ms = |t: libc::timeval| t.tv_sec as f64 * 1000.0 + t.tv_usec as f64 / 1000.0;
    // ru_maxrss 단위: macOS는 바이트, Linux는 KiB
    let unit = if cfg!(target_os = "macos") { 1 } else { 1024 };
    Ok(Outcome {
        exit_code: if libc::WIFEXITED(status) {
            libc::WEXITSTATUS(status)
        } else {
            128 + libc::WTERMSIG(status)
        },
        timed_out,
        wall_ms: round3(wall_ms),
        cpu_ms: round3(ms(usage.ru_utime) + ms(usage.ru_stime)),
        peak_memory_bytes: usage.ru_maxrss as u64 * unit,
    })
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}
