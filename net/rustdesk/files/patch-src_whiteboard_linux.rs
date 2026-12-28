freebsd: replace loginctl and /proc

--- src/whiteboard/linux.rs.orig	2026-12-27 13:26:03 UTC
+++ src/whiteboard/linux.rs
@@ -62,17 +62,17 @@ extern "C" {
 const SHAPE_INPUT: std::ffi::c_int = 2;
 
 fn get_display_from_xwayland() -> Option<String> {
-    if let Ok(output) = crate::platform::run_cmds("pgrep -a Xwayland") {
-        // 1410 /usr/bin/Xwayland :1 -auth /run/user/1000/xauth_RoDZey -listenfd 8 -listenfd 9 -displayfd 76 -wm 78 -rootless -enable-ei-portal
-        if output.contains("Xwayland") {
-            if let Some(display) = output.split_whitespace().nth(2) {
-                if display.starts_with(':') {
-                    return Some(display.to_string());
-                }
-            }
-        }
-    }
-    None
+    use crate::platform::linux::process;
+    // /usr/bin/Xwayland :1 -auth /run/user/1000/xauth_RoDZey -listenfd 8 -listenfd 9 -displayfd 76 -wm 78 -rootless -enable-ei-portal
+    process::owned_pids(None)
+        .into_iter()
+        .filter(|&pid| process::name(pid).is_ok_and(|name| name.starts_with(b"Xwayland")))
+        .filter_map(|pid| process::command_line(pid).ok())
+        .filter_map(|line| {
+            let display = line.split(|&byte| byte == 0).nth(1)?;
+            Some(String::from_utf8_lossy(display).into_owned())
+        })
+        .find(|display| display.starts_with(':'))
 }
 
 fn preset_env() -> bool {
