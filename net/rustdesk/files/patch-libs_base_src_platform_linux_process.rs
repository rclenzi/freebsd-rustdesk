freebsd: replace loginctl and /proc
freebsd: run as a system service
freebsd: read the command line of the program with sysctl

--- libs/base/src/platform/linux/process.rs.orig	2026-12-27 13:26:03 UTC
+++ libs/base/src/platform/linux/process.rs
@@ -0,0 +1,390 @@
+//! Process lookups that Linux answers from `/proc`, which FreeBSD does not mount by default.
+//!
+//! The byte strings have the layout of `/proc/<pid>/cmdline` and `/proc/<pid>/environ` on both
+//! systems: entries terminated by NUL.
+
+use hbb_common::regex::Regex;
+use std::{
+    ffi::{OsStr, OsString},
+    io,
+    os::unix::ffi::OsStrExt,
+    path::PathBuf,
+};
+
+pub use imp::{command_line, environment, executable, name, owned_pids, runtime_directory};
+
+/// The same as `std::env::args_os`, which has nothing in a library unless the C library gives the
+/// arguments to its constructors and the standard library of Rust knows it. That is glibc only.
+pub fn args_os() -> impl Iterator<Item = OsString> {
+    let line = command_line(std::process::id()).unwrap_or_default();
+    split_arguments(&line).collect::<Vec<_>>().into_iter()
+}
+
+/// The same as `std::env::args`, see `args_os`.
+pub fn args() -> impl Iterator<Item = String> {
+    args_os().map(|argument| argument.to_string_lossy().into_owned())
+}
+
+fn split_arguments(line: &[u8]) -> impl Iterator<Item = OsString> + '_ {
+    line.split_inclusive(|&byte| byte == 0)
+        .map(|argument| argument.strip_suffix(&[0]).unwrap_or(argument))
+        .map(|argument| OsStr::from_bytes(argument).to_owned())
+}
+
+/// Kills the processes with a command line that matches `pattern`, as `pkill -9 -f` does.
+pub fn kill_matching(pattern: &Regex) {
+    // The kernel and init(8) have the first two numbers. For kill(2) 0 is not a process, but all
+    // those of the group of the caller.
+    for pid in owned_pids(None).into_iter().filter(|&pid| pid > 1) {
+        let Ok(line) = command_line(pid) else {
+            continue;
+        };
+        if pattern.is_match(&String::from_utf8_lossy(&line).replace('\0', " ")) {
+            // SAFETY: kill(2) does not touch the memory of this process.
+            unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) };
+        }
+    }
+}
+
+/// The value of `name` in the environment of `pid`, empty when it is not set or not readable.
+pub fn environment_variable(pid: u32, name: &str) -> String {
+    let environ = environment(pid).unwrap_or_default();
+    environ
+        .split(|&byte| byte == 0)
+        .filter_map(|entry| {
+            let eq = entry.iter().position(|&byte| byte == b'=')?;
+            (&entry[..eq] == name.as_bytes()).then(|| String::from_utf8_lossy(&entry[eq + 1..]))
+        })
+        .last()
+        .unwrap_or_default()
+        .into_owned()
+}
+
+#[cfg(not(target_os = "freebsd"))]
+mod imp {
+    use super::*;
+    use std::os::unix::fs::MetadataExt;
+
+    /// Where the programs of `uid` keep their sockets.
+    pub fn runtime_directory(uid: u32) -> PathBuf {
+        PathBuf::from(format!("/run/user/{uid}"))
+    }
+
+    /// The processes of `uid`, or of everybody without one.
+    pub fn owned_pids(uid: Option<u32>) -> Vec<u32> {
+        let Ok(entries) = std::fs::read_dir("/proc") else {
+            return Vec::new();
+        };
+        entries
+            .flatten()
+            .filter_map(|entry| {
+                let pid = entry.file_name().to_str()?.parse().ok()?;
+                let owned = match uid {
+                    Some(uid) => entry.metadata().ok()?.uid() == uid,
+                    None => true,
+                };
+                owned.then_some(pid)
+            })
+            .collect()
+    }
+
+    /// The file name of the program, cut to the length the system keeps.
+    pub fn name(pid: u32) -> io::Result<Vec<u8>> {
+        let mut name = std::fs::read(format!("/proc/{pid}/comm"))?;
+        name.pop();
+        Ok(name)
+    }
+
+    pub fn command_line(pid: u32) -> io::Result<Vec<u8>> {
+        std::fs::read(format!("/proc/{pid}/cmdline"))
+    }
+
+    pub fn environment(pid: u32) -> io::Result<Vec<u8>> {
+        std::fs::read(format!("/proc/{pid}/environ"))
+    }
+
+    pub fn executable(pid: u32) -> io::Result<PathBuf> {
+        std::fs::read_link(format!("/proc/{pid}/exe"))
+    }
+}
+
+#[cfg(target_os = "freebsd")]
+mod imp {
+    use super::*;
+    use std::{
+        ffi::OsString,
+        mem,
+        os::unix::{ffi::OsStringExt, fs::MetadataExt},
+        ptr,
+    };
+
+    /// Extra room for processes that start between the two `sysctl` calls.
+    const SPARE_PROCESSES: usize = 64;
+
+    /// Where the programs of `uid` keep their sockets. The place depends on what created it, for
+    /// example pam_xdg(8), so take it from them.
+    pub fn runtime_directory(uid: u32) -> PathBuf {
+        let known = owned_pids(Some(uid))
+            .into_iter()
+            .map(|pid| environment_variable(pid, "XDG_RUNTIME_DIR"));
+        owned_directory(known, uid).unwrap_or_else(|| PathBuf::from(format!("/run/user/{uid}")))
+    }
+
+    /// The first of `paths` that is a directory of `uid`. Users choose their environment, and root
+    /// must not follow it to a directory of somebody else.
+    pub(super) fn owned_directory(
+        paths: impl IntoIterator<Item = String>,
+        uid: u32,
+    ) -> Option<PathBuf> {
+        paths.into_iter().map(PathBuf::from).find(|path| {
+            path.is_absolute()
+                && path
+                    .metadata()
+                    .is_ok_and(|metadata| metadata.is_dir() && metadata.uid() == uid)
+        })
+    }
+
+    /// The processes of `uid`, or of everybody without one.
+    pub fn owned_pids(uid: Option<u32>) -> Vec<u32> {
+        let (selector, argument) = match uid {
+            Some(uid) => (libc::KERN_PROC_UID, uid),
+            None => (libc::KERN_PROC_PROC, 0),
+        };
+        processes(selector, argument)
+            .map(|table| table.iter().map(|process| process.ki_pid as u32).collect())
+            .unwrap_or_default()
+    }
+
+    /// The file name of the program, cut to the length the system keeps.
+    pub fn name(pid: u32) -> io::Result<Vec<u8>> {
+        let table = processes(libc::KERN_PROC_PID, pid)?;
+        let process = table.first().ok_or(io::ErrorKind::NotFound)?;
+        Ok(process
+            .ki_comm
+            .iter()
+            .map(|&byte| byte as u8)
+            .take_while(|&byte| byte != 0)
+            .collect())
+    }
+
+    pub fn command_line(pid: u32) -> io::Result<Vec<u8>> {
+        read(libc::KERN_PROC_ARGS, pid, 0)
+    }
+
+    pub fn environment(pid: u32) -> io::Result<Vec<u8>> {
+        read(libc::KERN_PROC_ENV, pid, 0)
+    }
+
+    pub fn executable(pid: u32) -> io::Result<PathBuf> {
+        let mut path = read(libc::KERN_PROC_PATHNAME, pid, 0)?;
+        path.pop();
+        if path.is_empty() {
+            return Err(io::ErrorKind::NotFound.into());
+        }
+        Ok(PathBuf::from(OsString::from_vec(path)))
+    }
+
+    fn processes(selector: libc::c_int, argument: u32) -> io::Result<Vec<libc::kinfo_proc>> {
+        let record = mem::size_of::<libc::kinfo_proc>();
+        let table = read(selector, argument, SPARE_PROCESSES * record)?;
+        Ok(table
+            .chunks_exact(record)
+            // SAFETY: the kernel fills the table with `kinfo_proc` records, and the read does
+            // not need the buffer to be aligned for them.
+            .map(|chunk| unsafe { ptr::read_unaligned(chunk.as_ptr().cast()) })
+            .collect())
+    }
+
+    /// Reads `kern.proc.<selector>.<argument>`, with `spare` bytes for a value that grows
+    /// between asking for its size and fetching it.
+    fn read(selector: libc::c_int, argument: u32, spare: usize) -> io::Result<Vec<u8>> {
+        let mib = [
+            libc::CTL_KERN,
+            libc::KERN_PROC,
+            selector,
+            argument as libc::c_int,
+        ];
+        let mut length = 0;
+        sysctl(&mib, ptr::null_mut(), &mut length)?;
+        let mut value = vec![0u8; length + spare];
+        length = value.len();
+        sysctl(&mib, value.as_mut_ptr(), &mut length)?;
+        value.truncate(length);
+        Ok(value)
+    }
+
+    fn sysctl(mib: &[libc::c_int], value: *mut u8, length: &mut usize) -> io::Result<()> {
+        // SAFETY: `value` is null or points to `length` writable bytes, and nothing is set.
+        let status = unsafe {
+            libc::sysctl(
+                mib.as_ptr(),
+                mib.len() as libc::c_uint,
+                value.cast(),
+                length,
+                ptr::null(),
+                0,
+            )
+        };
+        if status == 0 {
+            Ok(())
+        } else {
+            Err(io::Error::last_os_error())
+        }
+    }
+}
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+    use std::process::{Child, Command};
+
+    const NOBODY: u32 = 65534;
+
+    struct Sleeper(Child);
+
+    impl Sleeper {
+        fn spawn() -> Self {
+            let child = Command::new("sleep")
+                .arg("30")
+                .env("RUSTDESK_PROCESS_TEST", "a=b c")
+                .spawn()
+                .expect("sleep must start");
+            let sleeper = Self(child);
+            // The child shows the command line of this test until its execve(2).
+            for _ in 0..100 {
+                if command_line(sleeper.pid()).is_ok_and(|line| line == b"sleep\x0030\0") {
+                    break;
+                }
+                std::thread::sleep(std::time::Duration::from_millis(10));
+            }
+            sleeper
+        }
+
+        fn pid(&self) -> u32 {
+            self.0.id()
+        }
+    }
+
+    impl Drop for Sleeper {
+        fn drop(&mut self) {
+            self.0.kill().ok();
+            self.0.wait().ok();
+        }
+    }
+
+    fn uid() -> u32 {
+        // SAFETY: getuid(2) cannot fail.
+        unsafe { libc::getuid() }
+    }
+
+    #[test]
+    fn lists_the_processes_of_a_user() {
+        let me = std::process::id();
+        assert!(owned_pids(Some(uid())).contains(&me));
+        assert!(owned_pids(None).contains(&me));
+        assert!(!owned_pids(Some(NOBODY)).contains(&me));
+    }
+
+    #[test]
+    fn reads_the_command_line() {
+        let sleeper = Sleeper::spawn();
+        assert_eq!(command_line(sleeper.pid()).unwrap(), b"sleep\x0030\0");
+        assert_eq!(name(sleeper.pid()).unwrap(), b"sleep");
+    }
+
+    #[test]
+    fn reads_one_environment_variable() {
+        let sleeper = Sleeper::spawn();
+        let read = |name| environment_variable(sleeper.pid(), name);
+        assert_eq!(read("RUSTDESK_PROCESS_TEST"), "a=b c");
+        assert_eq!(read("RUSTDESK_PROCESS"), "");
+    }
+
+    #[test]
+    fn finds_the_executable() {
+        let found = executable(std::process::id()).unwrap();
+        assert_eq!(found, std::env::current_exe().unwrap());
+    }
+
+    #[test]
+    fn kills_only_the_processes_that_match() {
+        let mut server = Command::new("sh")
+            .args(["-c", "sleep 30; :", "process-test", "--server"])
+            .spawn()
+            .expect("sh must start");
+        let mut other = Command::new("sh")
+            .args(["-c", "sleep 30; :", "process-test", "--tray"])
+            .spawn()
+            .expect("sh must start");
+        // Both show the command line of this test until their execve(2).
+        for pid in [server.id(), other.id()] {
+            for _ in 0..100 {
+                if command_line(pid).is_ok_and(|line| line.starts_with(b"sh\0")) {
+                    break;
+                }
+                std::thread::sleep(std::time::Duration::from_millis(10));
+            }
+        }
+
+        kill_matching(&Regex::new("process-test +--server").unwrap());
+
+        use std::os::unix::process::ExitStatusExt;
+        let status = server.wait().unwrap();
+        assert_eq!(status.signal(), Some(libc::SIGKILL));
+        assert!(other.try_wait().unwrap().is_none());
+        other.kill().unwrap();
+        other.wait().unwrap();
+    }
+
+    #[test]
+    fn keeps_the_empty_arguments() {
+        let split = |line: &[u8]| split_arguments(line).collect::<Vec<_>>();
+        assert_eq!(
+            split(b"rustdesk\0--option\0\0"),
+            ["rustdesk", "--option", ""]
+        );
+        assert_eq!(split(b"rustdesk\0"), ["rustdesk"]);
+        assert!(split(b"").is_empty());
+    }
+
+    #[test]
+    fn reads_the_arguments_of_this_process() {
+        assert!(args_os().eq(std::env::args_os()));
+        assert!(args().eq(std::env::args()));
+    }
+
+    #[cfg(target_os = "freebsd")]
+    #[test]
+    fn takes_the_runtime_directory_from_the_first_that_belongs_to_the_user() {
+        use super::imp::owned_directory;
+        let mine = std::env::temp_dir().join(format!("rustdesk-runtime-{}", std::process::id()));
+        std::fs::create_dir_all(&mine).unwrap();
+        let file = mine.join("file");
+        std::fs::write(&file, "").unwrap();
+        let candidates = |paths: &[&std::path::Path]| {
+            paths
+                .iter()
+                .map(|path| path.to_string_lossy().into_owned())
+                .collect::<Vec<_>>()
+        };
+        let root = std::path::Path::new("/");
+        let missing = mine.join("missing");
+        let relative = std::path::Path::new(".");
+
+        let all = candidates(&[relative, &missing, &file, root, &mine]);
+        assert_eq!(owned_directory(all, uid()), Some(mine.clone()));
+        let others = candidates(&[relative, &missing, &file, root]);
+        assert_eq!(owned_directory(others, uid()), None);
+        assert_eq!(owned_directory(candidates(&[&mine]), NOBODY), None);
+        std::fs::remove_dir_all(&mine).unwrap();
+    }
+
+    #[test]
+    fn fails_for_a_process_that_does_not_exist() {
+        let missing = i32::MAX as u32;
+        assert!(command_line(missing).is_err());
+        assert!(executable(missing).is_err());
+        assert!(name(missing).is_err());
+        assert_eq!(environment_variable(missing, "HOME"), "");
+    }
+}
