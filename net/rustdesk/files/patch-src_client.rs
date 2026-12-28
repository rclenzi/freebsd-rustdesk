freebsd: tell the other side that the platform is Linux

--- src/client.rs.orig	2026-12-27 13:26:03 UTC
+++ src/client.rs
@@ -3841,7 +3841,7 @@ impl LoginConfigHandler {
             .collect::<Vec<_>>()
             .join(" ");
         #[cfg(not(target_os = "android"))]
-        let my_platform = hbb_common::whoami::platform().to_string();
+        let my_platform = crate::my_platform();
         #[cfg(target_os = "android")]
         let my_platform = "Android".into();
         let hwid = if self.get_option("trust-this-device") == "Y" {
