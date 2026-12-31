freebsd: read the command line of the program with sysctl
freebsd: ask ConsoleKit2 for the sessions

--- src/platform/linux/terminal.rs.orig	2026-12-27 13:26:03 UTC
+++ src/platform/linux/terminal.rs
@@ -1,4 +1,6 @@
-use super::{CMD_LOGINCTL, LOGIND_SESSION_ARG};
+#[cfg(not(target_os = "freebsd"))]
+use super::CMD_LOGINCTL;
+use super::LOGIND_SESSION_ARG;
 use dbus::{
     blocking::{stdintf::org_freedesktop_dbus::Properties, Connection},
     Path,
@@ -15,7 +17,7 @@ const LOGIN1: &str = "org.freedesktop.login1";
 const LOGIN1_PATH: &str = "/org/freedesktop/login1";
 
 pub(crate) async fn is_allowed() -> ResultType<bool> {
-    let arg = std::env::args_os().nth(2).unwrap_or_default();
+    let arg = crate::common::args_os().nth(2).unwrap_or_default();
     let selector = logind_selector(arg.to_str().filter(|_| crate::is_server()));
     session_allows_terminal(users::get_effective_uid(), selector).await
 }
@@ -33,15 +35,14 @@ async fn session_allows_terminal(uid: u32, selector: Option<&str>) -> ResultType
         return Ok(true);
     }
     let Some(id) = selector else { return Ok(false) };
-    let mut cmd = tokio::process::Command::new(CMD_LOGINCTL.as_str());
-    cmd.kill_on_drop(true).args(["show-session", "--all"]);
+    let mut args = vec!["show-session", "--all"];
     for field in [
         "Id", "User", "Class", "State", "Remote", "Seat", "Type", "Display",
     ] {
-        cmd.args(["-p", field]);
+        args.extend(["-p", field]);
     }
-    cmd.args(["--", id]);
-    let output = timeout(SESSION_LOOKUP_TIMEOUT_MS, cmd.output())
+    args.extend(["--", id]);
+    let output = timeout(SESSION_LOOKUP_TIMEOUT_MS, loginctl(args))
         .await
         .context("loginctl show-session timed out")?
         .context("could not run loginctl show-session")?;
@@ -57,6 +58,19 @@ async fn session_allows_terminal(uid: u32, selector: Option<&str>) -> ResultType
     verify_display(check, local_x11_session).await
 }
 
+#[cfg(not(target_os = "freebsd"))]
+async fn loginctl(args: Vec<&str>) -> std::io::Result<std::process::Output> {
+    let mut cmd = tokio::process::Command::new(CMD_LOGINCTL.as_str());
+    cmd.kill_on_drop(true).args(args).output().await
+}
+
+#[cfg(target_os = "freebsd")]
+async fn loginctl(args: Vec<&str>) -> std::io::Result<std::process::Output> {
+    let args: Vec<_> = args.into_iter().map(str::to_owned).collect();
+    let run = move || super::run_loginctl(Some(args.iter().map(String::as_str).collect()));
+    tokio::task::spawn_blocking(run).await?
+}
+
 enum DisplayCheck<'a> {
     Matched,
     SocketSession { number: u32, session: &'a str },
