freebsd: tell the other side that the platform is Linux

--- src/server/connection.rs.orig	2026-12-27 13:26:03 UTC
+++ src/server/connection.rs
@@ -2053,7 +2053,7 @@ impl Connection<'_> {
         #[cfg(not(target_os = "android"))]
         {
             pi.hostname = crate::whoami_hostname();
-            pi.platform = hbb_common::whoami::platform().to_string();
+            pi.platform = crate::my_platform();
         }
         #[cfg(target_os = "android")]
         {
