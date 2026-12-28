freebsd: read the command line of the program with sysctl

--- src/platform/linux/terminal.rs.orig	2026-12-27 13:26:03 UTC
+++ src/platform/linux/terminal.rs
@@ -15,7 +15,7 @@ const LOGIN1: &str = "org.freedesktop.login1";
 const LOGIN1_PATH: &str = "/org/freedesktop/login1";
 
 pub(crate) async fn is_allowed() -> ResultType<bool> {
-    let arg = std::env::args_os().nth(2).unwrap_or_default();
+    let arg = crate::common::args_os().nth(2).unwrap_or_default();
     let selector = logind_selector(arg.to_str().filter(|_| crate::is_server()));
     session_allows_terminal(users::get_effective_uid(), selector).await
 }
