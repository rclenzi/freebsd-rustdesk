freebsd: replace loginctl and /proc
freebsd: run as a system service
freebsd: read the command line of the program with sysctl
freebsd: unlock the settings with pkexec
freebsd: ask ConsoleKit2 for the sessions
freebsd: give the D-Bus of the session to its server
freebsd: find the X authorization of any desktop
freebsd: give 256 colors to the remote terminal

--- src/platform/linux.rs.orig	2026-12-27 13:26:03 UTC
+++ src/platform/linux.rs
@@ -3,13 +3,20 @@ use crate::server::uinput::session as uinput_session;
 use desktop::Desktop;
 pub use base::platform::linux::*;
 
+#[cfg(target_os = "freebsd")]
+mod polkit;
+mod service;
 pub(crate) mod terminal;
+#[cfg(target_os = "freebsd")]
+mod user;
+#[cfg(target_os = "freebsd")]
+pub use user::run_as_user;
 
 #[cfg(feature = "drm")]
 pub fn dispatch_wayland_display_probe() {
     use std::ffi::OsStr;
 
-    if std::env::args_os().nth(1).as_deref() == Some(OsStr::new(WAYLAND_DISPLAY_PROBE_ARG)) {
+    if crate::common::args_os().nth(1).as_deref() == Some(OsStr::new(WAYLAND_DISPLAY_PROBE_ARG)) {
         wayland_display_probe_child_main();
     }
 }
@@ -27,7 +34,6 @@ use base::message_proto::{DisplayInfo, Resolution};
 use libxdo_sys::{self, xdo_t, Window};
 use std::{
     cell::RefCell,
-    ffi::{OsStr, OsString},
     path::{Path, PathBuf},
     process::{Child, Command},
     string::String,
@@ -35,6 +41,8 @@ use std::{
     sync::Arc,
     time::{Duration, Instant},
 };
+#[cfg(not(target_os = "freebsd"))]
+use std::ffi::{OsStr, OsString};
 use terminfo::{capability as cap, Database};
 use wallpaper;
 
@@ -424,10 +432,14 @@ fn is_tty_greeter_session(sid: &str) -> bool {
     if sid.is_empty() {
         return false;
     }
-    let failure = match Command::new(CMD_LOGINCTL.as_str())
-        .args(["show-session", "-p", "Class", "-p", "Type", sid])
-        .output()
-    {
+    let failure = match run_loginctl(Some(vec![
+        "show-session",
+        "-p",
+        "Class",
+        "-p",
+        "Type",
+        sid,
+    ])) {
         Ok(output) if output.status.success() => {
             return is_tty_greeter_props(&String::from_utf8_lossy(&output.stdout));
         }
@@ -910,6 +922,8 @@ fn supports_256_colors(db: &Database) -> bool {
 
 fn term_supports_256_colors(term: &str) -> bool {
     match term {
+        // The base system describes it, in termcap(5) instead of terminfo.
+        TERM_XTERM_256COLOR if cfg!(target_os = "freebsd") => true,
         TERM_XTERM_256COLOR => DATABASE_XTERM_256COLOR
             .as_ref()
             .map_or(false, |db| supports_256_colors(db)),
@@ -982,39 +996,14 @@ fn get_all_term_values(uid: &str) -> Vec<String> {
         return Vec::new();
     };
 
-    let Ok(entries) = std::fs::read_dir("/proc") else {
-        return Vec::new();
-    };
-
     let mut terms = Vec::new();
 
-    for entry in entries.flatten() {
-        let file_name = entry.file_name();
-        let Some(pid_str) = file_name.to_str() else {
-            continue;
-        };
-        if !pid_str.chars().all(|c| c.is_ascii_digit()) {
-            continue;
-        }
-
-        let proc_path = entry.path();
-
-        // Check if process belongs to the specified uid
-        if let Ok(meta) = std::fs::metadata(&proc_path) {
-            use std::os::unix::fs::MetadataExt;
-            if meta.uid() != uid_num {
-                continue;
-            }
-        } else {
-            continue;
-        }
-
+    for pid in process::owned_pids(Some(uid_num)) {
         // Check cmdline matches process pattern
         // /proc/<pid>/cmdline is a sequence of null-terminated strings; the first
         // one (argv[0]) is the executable path. Match the regex only against that
         // to avoid false positives from arguments (e.g., "python /path/to/bash-script.py").
-        let cmdline_path = proc_path.join("cmdline");
-        let Ok(cmdline) = std::fs::read(&cmdline_path) else {
+        let Ok(cmdline) = process::command_line(pid) else {
             continue;
         };
         let exe_end = cmdline
@@ -1027,8 +1016,7 @@ fn get_all_term_values(uid: &str) -> Vec<String> {
         }
 
         // Read environ and extract TERM
-        let environ_path = proc_path.join("environ");
-        let Ok(environ) = std::fs::read(&environ_path) else {
+        let Ok(environ) = process::environment(pid) else {
             continue;
         };
 
@@ -1232,10 +1220,13 @@ fn set_x11_env(desktop: &Desktop) {
 
 #[inline]
 fn stop_rustdesk_servers() {
-    let _ = run_cmds(&format!(
-        r##"ps -ef | grep -E '{} +--server' | awk '{{print $2}}' | xargs -r kill -9"##,
-        crate::get_app_name().to_lowercase(),
-    ));
+    match Regex::new(&format!(
+        "{} +--server",
+        crate::get_app_name().to_lowercase()
+    )) {
+        Ok(servers) => process::kill_matching(&servers),
+        Err(err) => log::error!("Failed to stop the servers: {err}"),
+    }
 }
 
 fn should_start_server(
@@ -1306,6 +1297,7 @@ fn should_start_server(
 // A --server started while the system enters sleep probes the GPU encoders, and NVENC init during
 // suspend entry can hang the NVIDIA driver (#17208). logind keeps PreparingForSleep set from the
 // sleep request until the system has resumed, so the start is retried by the loop after wake.
+#[cfg(not(target_os = "freebsd"))]
 fn is_system_preparing_for_sleep() -> bool {
     use dbus::blocking::{stdintf::org_freedesktop_dbus::Properties, Connection};
     let preparing = Connection::new_system().and_then(|conn| {
@@ -1337,6 +1329,12 @@ fn is_system_preparing_for_sleep() -> bool {
     }
 }
 
+/// ConsoleKit2 only tells the moment when the sleep begins.
+#[cfg(target_os = "freebsd")]
+fn is_system_preparing_for_sleep() -> bool {
+    false
+}
+
 // to-do: stop_server(&mut user_server); may not stop child correctly
 // stop_rustdesk_servers() is just a temp solution here.
 fn force_stop_server() {
@@ -1632,7 +1630,7 @@ pub fn get_active_userid_cached() -> Option<u32> {
 }
 
 fn get_cm() -> bool {
-    // Runs twice a second in the service loop, so walk /proc rather than forking `ps aux`; that
+    // Runs twice a second in the service loop, so walk the processes rather than forking `ps aux`; that
     // fork is also what the `CMD_PS` audit-message workaround this replaces was for.
     let cm = format!(
         "{} --cm",
@@ -1640,7 +1638,7 @@ fn get_cm() -> bool {
             .unwrap_or_default()
             .to_string_lossy()
     );
-    any_process(None, "cmdline", |cmdline| cmdline.contains(&cm))
+    any_process(None, process::command_line, |cmdline| cmdline.contains(&cm))
 }
 
 pub fn is_login_wayland() -> bool {
@@ -1799,6 +1797,7 @@ fn is_opensuse() -> bool {
     false
 }
 
+#[cfg(not(target_os = "freebsd"))]
 pub fn run_as_user<I, K, V>(
     arg: Vec<&str>,
     user: Option<(String, String)>,
@@ -1996,7 +1995,7 @@ pub fn is_installed() -> bool {
 }
 
 /// Get multiple environment variables from a process matching the given criteria.
-/// This version reads /proc directly instead of spawning shell commands.
+/// This version asks the system directly instead of spawning shell commands.
 ///
 /// # Arguments
 /// * `uid` - User ID to filter processes
@@ -2069,38 +2068,19 @@ where
     let mut best_count = 0usize;
     let mut best_mask: u64 = 0;
 
-    // Iterate /proc to find matching processes. `newest_first` is only for `get_envs_of_newest`,
+    // Go through the processes of the user. `newest_first` is only for `get_envs_of_newest`,
     // whose callers need the last PID-ordered match their `ps ... | tail -1` pipelines took;
-    // without it the order is whatever readdir returns, which is what `get_envs` has always used.
+    // without it the order is the one of the system, which is what `get_envs` has always used.
     // Neither order identifies the active session -- a user with two live graphical sessions has
     // one of each, and picking by PID guesses. See `Desktop::refresh` for who owns that question.
-    let Ok(entries) = std::fs::read_dir("/proc") else {
-        return best;
-    };
-    let mut pids: Vec<u32> = entries
-        .flatten()
-        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
-        .collect();
+    let mut pids = process::owned_pids(Some(uid_num));
     if newest_first {
         pids.sort_unstable_by(|a, b| b.cmp(a));
     }
 
     for pid in pids {
-        let proc_path = std::path::Path::new("/proc").join(pid.to_string());
-
-        // Check if process belongs to the specified uid
-        if let Ok(meta) = std::fs::metadata(&proc_path) {
-            use std::os::unix::fs::MetadataExt;
-            if meta.uid() != uid_num {
-                continue;
-            }
-        } else {
-            continue;
-        }
-
         // Check cmdline matches process pattern
-        let cmdline_path = proc_path.join("cmdline");
-        let Ok(cmdline) = std::fs::read(&cmdline_path) else {
+        let Ok(cmdline) = process::command_line(pid) else {
             continue;
         };
         let cmdline_str = String::from_utf8_lossy(&cmdline).replace('\0', " ");
@@ -2115,7 +2095,7 @@ where
         // between these two reads -- is a process carrying none of `names`, not a process to
         // skip: skipping it would hand `newest_first` on to an older PID, where the pipeline
         // this replaces stopped at the single PID its `tail -1` had already picked.
-        let environ = std::fs::read(proc_path.join("environ")).unwrap_or_default();
+        let environ = process::environment(pid).unwrap_or_default();
 
         let mut found = empty.clone();
         let mut found_count = 0usize;
@@ -2164,47 +2144,18 @@ where
     best
 }
 
-/// True when `pred` accepts the `/proc/<pid>/<file>` of any process, NULs turned into spaces,
+/// True when `pred` accepts what `read` finds out about any process, NULs turned into spaces,
 /// optionally only of processes owned by `uid`.
-/// Reads `/proc` directly instead of forking `ps` / `pgrep`, for the service-loop callers below.
-fn any_process<F: Fn(&str) -> bool>(uid: Option<u32>, file: &str, pred: F) -> bool {
-    let Ok(entries) = std::fs::read_dir("/proc") else {
-        return false;
-    };
-    for entry in entries.flatten() {
-        let file_name = entry.file_name();
-        let Some(pid_str) = file_name.to_str() else {
-            continue;
-        };
-        if !pid_str.chars().all(|c| c.is_ascii_digit()) {
-            continue;
-        }
-        let proc_path = entry.path();
-        if let Some(uid) = uid {
-            use std::os::unix::fs::MetadataExt;
-            match std::fs::metadata(&proc_path) {
-                Ok(meta) if meta.uid() == uid => {}
-                _ => continue,
-            }
-        }
-        let Ok(content) = std::fs::read(proc_path.join(file)) else {
-            continue;
-        };
-        if pred(&String::from_utf8_lossy(&content).replace('\0', " ")) {
-            return true;
-        }
-    }
-    false
-}
-
-#[inline]
-fn get_env_from_pid(name: &str, pid: &str) -> String {
-    let cmd = format!("cat /proc/{}/environ 2>/dev/null | tr '\\0' '\\n' | grep '^{}=' | tail -1 | sed 's/{}=//g'", pid, name, name);
-    if let Ok(x) = run_cmds(&cmd) {
-        x.trim_end().to_string()
-    } else {
-        "".to_owned()
-    }
+/// Asks the system directly instead of forking `ps` / `pgrep`, for the service-loop callers below.
+fn any_process<F: Fn(&str) -> bool>(
+    uid: Option<u32>,
+    read: fn(u32) -> std::io::Result<Vec<u8>>,
+    pred: F,
+) -> bool {
+    process::owned_pids(uid)
+        .into_iter()
+        .filter_map(|pid| read(pid).ok())
+        .any(|content| pred(&String::from_utf8_lossy(&content).replace('\0', " ")))
 }
 
 #[link(name = "gtk-3")]
@@ -2223,6 +2174,10 @@ pub fn exec_privileged(args: &[&str]) -> ResultType<Child> {
 */
 
 pub fn check_super_user_permission() -> ResultType<bool> {
+    #[cfg(target_os = "freebsd")]
+    if let Some(succeeded) = polkit::run("true") {
+        return Ok(succeeded);
+    }
     gtk_sudo::run(vec!["echo"])?;
     Ok(true)
 }
@@ -2466,7 +2421,7 @@ pub fn change_resolution_directly(name: &str, width: usize, height: usize) -> Re
 #[inline]
 pub fn is_xwayland_running(uid: &str) -> bool {
     // Same test as the `pgrep -a Xwayland` this replaces: the process name, not its command line.
-    any_process(uid.parse::<u32>().ok(), "comm", |comm| {
+    any_process(uid.parse::<u32>().ok(), process::name, |comm| {
         comm.contains("Xwayland")
     })
 }
@@ -2759,10 +2714,7 @@ mod desktop {
                 return String::new();
             }
 
-            match Command::new(CMD_LOGINCTL.as_str())
-                .args(["show-session", "-p", "Display", session])
-                .output()
-            {
+            match run_loginctl(Some(vec!["show-session", "-p", "Display", session])) {
                 Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
                     .trim()
                     .strip_prefix("Display=")
@@ -2794,7 +2746,7 @@ mod desktop {
 
         fn get_xauth_from_xorg(&mut self) {
             if let Ok(output) = run_cmds(&format!(
-                "ps -u {} -f | grep 'Xorg' | grep -v 'grep'",
+                "ps -ww -o user,pid,args -U {} | grep 'Xorg' | grep -v 'grep'",
                 &self.uid
             )) {
                 for line in output.lines() {
@@ -2809,9 +2761,11 @@ mod desktop {
                             {
                                 self.xauth = v.to_string();
                             } else {
-                                if let Some(pid) = line.split_whitespace().nth(1) {
+                                if let Some(pid) =
+                                    line.split_whitespace().nth(1).and_then(|v| v.parse().ok())
+                                {
                                     let mut base_dir: String = String::from("/home"); // default pattern
-                                    let home_dir = get_env_from_pid("HOME", pid);
+                                    let home_dir = process::environment_variable(pid, "HOME");
                                     if home_dir.is_empty() {
                                         if let Some(home) = get_user_home_by_name(&self.username) {
                                             base_dir = home.as_path().to_string_lossy().to_string();
@@ -2833,6 +2787,32 @@ mod desktop {
             }
         }
 
+        #[cfg(target_os = "freebsd")]
+        fn get_dbus_and_xauth_of_programs(&mut self) {
+            // Each session has an address of its own: there is no `bus` in the runtime directory
+            // for the programs to find.
+            self.dbus = user::session_variable(
+                &self.uid,
+                &self.display,
+                ENV_KEY_DBUS_SESSION_BUS_ADDRESS,
+                |_| true,
+            );
+            // A session with only a window manager has none of the programs that `get_xauth_x11`
+            // knows, and the file is not always in the home directory.
+            let exists = |file: &str| Path::new(file).exists();
+            if !exists(&self.xauth) {
+                let xauth = user::session_variable(
+                    &self.uid,
+                    &self.display,
+                    ENV_KEY_XAUTHORITY,
+                    exists,
+                );
+                if !xauth.is_empty() {
+                    self.xauth = xauth;
+                }
+            }
+        }
+
         fn get_xauth_x11(&mut self) {
             // try by direct access to window manager process by name
             let tray = format!("{} +--tray", crate::get_app_name().to_lowercase());
@@ -2867,9 +2847,13 @@ mod desktop {
 
             // fallback to default file name
             if self.xauth.is_empty() {
-                let gdm = format!("/run/user/{}/gdm/Xauthority", self.uid);
-                self.xauth = if std::path::Path::new(&gdm).exists() {
-                    gdm
+                let gdm = self
+                    .uid
+                    .parse()
+                    .map(|uid| process::runtime_directory(uid).join("gdm/Xauthority"))
+                    .unwrap_or_default();
+                self.xauth = if gdm.exists() {
+                    gdm.to_string_lossy().into_owned()
                 } else {
                     let username = &self.username;
                     match get_user_home_by_name(username) {
@@ -3010,6 +2994,8 @@ mod desktop {
             } else {
                 self.get_display_x11();
                 self.get_xauth_x11();
+                #[cfg(target_os = "freebsd")]
+                self.get_dbus_and_xauth_of_programs();
             }
         }
     }
@@ -3258,6 +3244,7 @@ impl WakeLock {
     }
 }
 
+#[cfg(not(target_os = "freebsd"))]
 fn has_cmd(cmd: &str) -> bool {
     std::process::Command::new("which")
         .arg(cmd)
@@ -3267,6 +3254,10 @@ fn has_cmd(cmd: &str) -> bool {
 }
 
 pub fn run_cmds_privileged(cmds: &str) -> bool {
+    #[cfg(target_os = "freebsd")]
+    if let Some(succeeded) = polkit::run(cmds) {
+        return succeeded;
+    }
     crate::platform::gtk_sudo::run(vec![cmds]).is_ok()
 }
 
@@ -3320,24 +3311,23 @@ fn switch_service(stop: bool) -> String {
         let src2 = shell_quote(&format!("{}/{}/{}2.toml", home, config_subdir, app_name0));
         let dst = shell_quote(&format!("/root/{}/", config_subdir));
 
-        format!("cp -f {} {}; cp -f {} {};", src1, dst, src2, dst)
+        // The service has not run yet when it was not started with the installation.
+        format!("mkdir -p {dst}; cp -f {src1} {dst}; cp -f {src2} {dst};")
     } else {
         "".to_owned()
     }
 }
 
 pub fn uninstall_service(show_new_window: bool, _: bool) -> bool {
-    if !has_cmd("systemctl") {
+    let app_name = crate::get_app_name().to_lowercase();
+    if !service::is_installed(&app_name) {
         // Failed when installed + flutter run + started by `show_new_window`.
         return false;
     }
     log::info!("Uninstalling service...");
     let cp = switch_service(true);
-    let app_name = crate::get_app_name().to_lowercase();
     // systemctl kill rustdesk --tray, execute cp first
-    if !run_cmds_privileged(&format!(
-        "{cp} systemctl disable {app_name}; systemctl stop {app_name};"
-    )) {
+    if !run_cmds_privileged(&format!("{cp} {}", service::disable(&app_name))) {
         Config::set_option("stop-service".into(), "".into());
         return true;
     }
@@ -3350,15 +3340,13 @@ pub fn uninstall_service(show_new_window: bool, _: bool) -> bool {
 
 pub fn install_service() -> bool {
     let _installing = crate::platform::InstallingService::new();
-    if !has_cmd("systemctl") {
+    let app_name = crate::get_app_name().to_lowercase();
+    if !service::is_installed(&app_name) {
         return false;
     }
     log::info!("Installing service...");
     let cp = switch_service(false);
-    let app_name = crate::get_app_name().to_lowercase();
-    if !run_cmds_privileged(&format!(
-        "{cp} systemctl enable {app_name}; systemctl start {app_name};"
-    )) {
+    if !run_cmds_privileged(&format!("{cp} {}", service::enable(&app_name))) {
         Config::set_option("stop-service".into(), "Y".into());
     }
     true
@@ -3367,9 +3355,7 @@ pub fn install_service() -> bool {
 fn check_if_stop_service() {
     if Config::get_option("stop-service".into()) == "Y" {
         let app_name = crate::get_app_name().to_lowercase();
-        allow_err!(run_cmds(&format!(
-            "systemctl disable {app_name}; systemctl stop {app_name}"
-        )));
+        allow_err!(run_cmds(&service::disable(&app_name)));
     }
 }
 
