freebsd: run as a system service

--- src/platform/linux/polkit.rs.orig	2026-12-27 13:26:03 UTC
+++ src/platform/linux/polkit.rs
@@ -0,0 +1,45 @@
+//! Commands that run as root after the desktop asks for the password of an administrator.
+
+use base::platform::linux::CMD_SH;
+use std::process::Command;
+
+/// The exit status of pkexec(1) when it did not get an authorization, or could not ask for one.
+const NOT_AUTHORIZED: i32 = 127;
+
+/// Whether `cmds` succeeded, or nothing when there is no way to ask for the password here.
+pub fn run(cmds: &str) -> Option<bool> {
+    let status = Command::new("pkexec")
+        .args([CMD_SH.as_str(), "-c", cmds])
+        // With a shell that is not in shells(5), pkexec(1) refuses to run anything.
+        .env_remove("SHELL")
+        .status();
+    match status {
+        Ok(status) => outcome(status.code()),
+        Err(err) => {
+            hbb_common::log::info!("pkexec is not available: {err}");
+            None
+        }
+    }
+}
+
+fn outcome(code: Option<i32>) -> Option<bool> {
+    (code != Some(NOT_AUTHORIZED)).then_some(code == Some(0))
+}
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    #[test]
+    fn a_dismissed_dialog_is_an_answer() {
+        assert_eq!(outcome(Some(0)), Some(true));
+        assert_eq!(outcome(Some(1)), Some(false));
+        assert_eq!(outcome(Some(126)), Some(false));
+        assert_eq!(outcome(None), Some(false));
+    }
+
+    #[test]
+    fn without_an_authorization_there_is_another_way_to_ask() {
+        assert_eq!(outcome(Some(127)), None);
+    }
+}
