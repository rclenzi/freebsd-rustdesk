freebsd: read the command line of the program with sysctl

--- src/platform/gtk_sudo.rs.orig	2026-12-27 13:26:03 UTC
+++ src/platform/gtk_sudo.rs
@@ -40,7 +40,7 @@ enum Message {
 
 pub fn run(cmds: Vec<&str>) -> ResultType<()> {
     // rustdesk service kill `rustdesk --` processes
-    let second_arg = std::env::args().nth(1).unwrap_or_default();
+    let second_arg = crate::common::args().nth(1).unwrap_or_default();
     let cmd_mode =
         second_arg.starts_with("--") && second_arg != "--tray" && second_arg != "--no-server";
     let mod_arg = if cmd_mode { "cmd" } else { "gui" };
@@ -57,10 +57,10 @@ pub fn run(cmds: Vec<&str>) -> ResultType<()> {
 
 pub fn exec() {
     let mut args = vec![];
-    for arg in std::env::args().skip(3) {
+    for arg in crate::common::args().skip(3) {
         args.push(arg);
     }
-    let cmd_mode = std::env::args().nth(2) == Some("cmd".to_string());
+    let cmd_mode = crate::common::args().nth(2) == Some("cmd".to_string());
     if cmd_mode {
         cmd(args);
     } else {
