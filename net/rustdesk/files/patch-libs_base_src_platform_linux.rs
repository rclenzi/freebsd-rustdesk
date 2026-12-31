freebsd: replace loginctl and /proc
freebsd: ask ConsoleKit2 for the sessions

--- libs/base/src/platform/linux.rs.orig	2026-12-27 13:26:03 UTC
+++ libs/base/src/platform/linux.rs
@@ -253,7 +253,16 @@ pub fn run_cmds(cmds: &str) -> ResultType<String> {
     Ok(String::from_utf8_lossy(&output.stdout).to_string())
 }
 
-fn run_loginctl(args: Option<Vec<&str>>) -> std::io::Result<std::process::Output> {
+#[cfg(target_os = "freebsd")]
+mod consolekit;
+
+#[cfg(target_os = "freebsd")]
+pub fn run_loginctl(args: Option<Vec<&str>>) -> std::io::Result<std::process::Output> {
+    consolekit::run(&args.unwrap_or_default())
+}
+
+#[cfg(not(target_os = "freebsd"))]
+pub fn run_loginctl(args: Option<Vec<&str>>) -> std::io::Result<std::process::Output> {
     if std::env::var("FLATPAK_ID").is_ok() {
         let mut l_args = CMD_LOGINCTL.to_string();
         if let Some(a) = args.as_ref() {
@@ -329,6 +338,8 @@ pub struct WaylandDisplayInfo {
     pub transform: i32,
 }
 
+pub mod process;
+
 /// The isolated socket-probe fallback, in its own file and behind the `wayland_probe` feature so
 /// the base Wayland path never compiles it. The DRM login-screen build turns it on.
 #[cfg(feature = "wayland_probe")]
