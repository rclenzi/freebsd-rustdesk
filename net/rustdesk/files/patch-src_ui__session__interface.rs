freebsd: tell the other side that the platform is Linux

--- src/ui_session_interface.rs.orig	2026-12-27 13:26:03 UTC
+++ src/ui_session_interface.rs
@@ -24,7 +24,7 @@ use hbb_common::{
         sync::mpsc,
         time::{Duration as TokioDuration, Instant},
     },
-    whoami, SessionID, Stream,
+    SessionID, Stream,
 };
 use rdev::{Event, EventType::*, KeyCode};
 #[cfg(all(feature = "vram", feature = "flutter"))]
@@ -671,7 +671,7 @@ impl<T: InvokeUiSession> Session<T> {
         if is_remote {
             self.peer_platform()
         } else {
-            whoami::platform().to_string()
+            crate::my_platform()
         }
     }
 
