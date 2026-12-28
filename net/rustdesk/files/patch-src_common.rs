freebsd: tell the other side that the platform is Linux
freebsd: read the command line of the program with sysctl

--- src/common.rs.orig	2026-12-27 13:26:03 UTC
+++ src/common.rs
@@ -98,13 +98,18 @@ lazy_static::lazy_static! {
     static ref PUBLIC_IPV6_ADDR: Arc<Mutex<(Option<SocketAddr>, Option<Instant>)>> = Default::default();
 }
 
+#[cfg(target_os = "freebsd")]
+pub use base::platform::linux::process::{args, args_os};
+#[cfg(not(target_os = "freebsd"))]
+pub use std::env::{args, args_os};
+
 lazy_static::lazy_static! {
     // Is server process, with "--server" args
-    static ref IS_SERVER: bool = std::env::args().nth(1) == Some("--server".to_owned());
+    static ref IS_SERVER: bool = args().nth(1) == Some("--server".to_owned());
     // Is server logic running. The server code can invoked to run by the main process if --server is not running.
     static ref SERVER_RUNNING: Arc<RwLock<bool>> = Default::default();
-    static ref IS_MAIN: bool = std::env::args().nth(1).map_or(true, |arg| !arg.starts_with("--"));
-    static ref IS_CM: bool = std::env::args().nth(1) == Some("--cm".to_owned());
+    static ref IS_MAIN: bool = args().nth(1).map_or(true, |arg| !arg.starts_with("--"));
+    static ref IS_CM: bool = args().nth(1) == Some("--cm".to_owned());
 }
 
 pub struct SimpleCallOnReturn {
@@ -940,6 +945,17 @@ pub fn username() -> String {
     return DEVICE_NAME.lock().unwrap().clone();
 }
 
+/// The platform as told to the other side, which chooses the keyboard map and the
+/// features by it. FreeBSD does what Linux does, and no other RustDesk knows its name.
+#[inline]
+pub fn my_platform() -> String {
+    if cfg!(target_os = "freebsd") {
+        PLATFORM_LINUX.to_owned()
+    } else {
+        whoami::platform().to_string()
+    }
+}
+
 // Exactly the implementation of "whoami::hostname()".
 // This wrapper is to suppress warnings.
 #[inline(always)]
@@ -3111,6 +3127,12 @@ mod tests {
         time::{interval, interval_at, sleep, Duration, Instant, Interval},
     };
 
+    #[test]
+    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
+    fn test_my_platform_is_known_to_other_systems() {
+        assert_eq!(my_platform(), PLATFORM_LINUX);
+    }
+
     #[test]
     fn relay_uuid_rejects_control_bytes_but_not_other_id_formats() {
         for uuid in [
