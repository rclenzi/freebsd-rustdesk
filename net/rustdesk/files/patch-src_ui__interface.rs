freebsd: read the command line of the program with sysctl

--- src/ui_interface.rs.orig	2026-12-27 13:26:03 UTC
+++ src/ui_interface.rs
@@ -136,7 +136,7 @@ pub fn run_without_install() {
 
 #[inline]
 pub fn show_run_without_install() -> bool {
-    let mut it = std::env::args();
+    let mut it = crate::common::args();
     if let Some(tmp) = it.next() {
         if crate::is_setup(&tmp) {
             return it.next() == None;
