freebsd: tell the other side that the platform is Linux

--- src/lan.rs.orig	2026-12-27 13:26:03 UTC
+++ src/lan.rs
@@ -1,5 +1,4 @@
 #[cfg(not(target_os = "ios"))]
-use hbb_common::whoami;
 use hbb_common::{
     allow_err,
     anyhow::bail,
@@ -58,7 +57,7 @@ pub(super) fn start_listening() -> ResultType<()> {
                                     id,
                                     hostname,
                                     username: crate::platform::get_active_username(),
-                                    platform: whoami::platform().to_string(),
+                                    platform: crate::my_platform(),
                                     ..Default::default()
                                 };
                                 msg_out.set_peer_discovery(peer);
