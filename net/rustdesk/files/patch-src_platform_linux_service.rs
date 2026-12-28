freebsd: run as a system service

--- src/platform/linux/service.rs.orig	2026-12-27 13:26:03 UTC
+++ src/platform/linux/service.rs
@@ -0,0 +1,43 @@
+//! The commands that control the system service.
+
+pub use imp::{disable, enable, is_installed};
+
+#[cfg(not(target_os = "freebsd"))]
+mod imp {
+    pub fn is_installed(_name: &str) -> bool {
+        super::super::has_cmd("systemctl")
+    }
+
+    /// Starts the service, now and with the system.
+    pub fn enable(name: &str) -> String {
+        format!("systemctl enable {name}; systemctl start {name};")
+    }
+
+    /// Stops the service, which then does not start with the system.
+    pub fn disable(name: &str) -> String {
+        format!("systemctl disable {name}; systemctl stop {name};")
+    }
+}
+
+#[cfg(target_os = "freebsd")]
+mod imp {
+    use std::path::Path;
+
+    /// Where the package installs the script of the service.
+    const SCRIPTS: &str = "/usr/local/etc/rc.d";
+
+    pub fn is_installed(name: &str) -> bool {
+        Path::new(SCRIPTS).join(name).exists()
+    }
+
+    /// Starts the service, now and with the system.
+    pub fn enable(name: &str) -> String {
+        format!("service {name} enable; service {name} start;")
+    }
+
+    /// Stops the service, which then does not start with the system. Once it is disabled, rc(8)
+    /// only stops it with `onestop`.
+    pub fn disable(name: &str) -> String {
+        format!("service {name} disable; service {name} onestop;")
+    }
+}
