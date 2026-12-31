freebsd: create the virtual keyboard and mouse

--- src/server/uinput.rs.orig	2026-12-27 13:26:03 UTC
+++ src/server/uinput.rs
@@ -1323,17 +1323,38 @@ mod mouce {
         time::Duration,
     };
 
-    pub const O_NONBLOCK: c_int = 2048;
+    pub const O_NONBLOCK: c_int = hbb_common::libc::O_NONBLOCK;
 
     /// ioctl and uinput definitions
-    const UI_ABS_SETUP: c_ulong = 1075598596;
-    const UI_SET_EVBIT: c_ulong = 1074025828;
-    const UI_SET_KEYBIT: c_ulong = 1074025829;
-    const UI_SET_RELBIT: c_ulong = 1074025830;
-    const UI_SET_ABSBIT: c_ulong = 1074025831;
-    const UI_DEV_SETUP: c_ulong = 1079792899;
-    const UI_DEV_CREATE: c_ulong = 21761;
-    const UI_DEV_DESTROY: c_uint = 21762;
+    #[cfg(not(target_os = "freebsd"))]
+    mod request {
+        use super::c_ulong;
+
+        pub const UI_ABS_SETUP: c_ulong = 1075598596;
+        pub const UI_SET_EVBIT: c_ulong = 1074025828;
+        pub const UI_SET_KEYBIT: c_ulong = 1074025829;
+        pub const UI_SET_RELBIT: c_ulong = 1074025830;
+        pub const UI_SET_ABSBIT: c_ulong = 1074025831;
+        pub const UI_DEV_SETUP: c_ulong = 1079792899;
+        pub const UI_DEV_CREATE: c_ulong = 21761;
+        pub const UI_DEV_DESTROY: c_ulong = 21762;
+    }
+    /// Those of `<dev/evdev/uinput.h>`: FreeBSD has the interface of Linux, and its own ioctl(2)
+    /// numbers.
+    #[cfg(target_os = "freebsd")]
+    mod request {
+        use super::c_ulong;
+
+        pub const UI_ABS_SETUP: c_ulong = 0x801c_5504;
+        pub const UI_SET_EVBIT: c_ulong = 0x2004_5564;
+        pub const UI_SET_KEYBIT: c_ulong = 0x2004_5565;
+        pub const UI_SET_RELBIT: c_ulong = 0x2004_5566;
+        pub const UI_SET_ABSBIT: c_ulong = 0x2004_5567;
+        pub const UI_DEV_SETUP: c_ulong = 0x805c_5503;
+        pub const UI_DEV_CREATE: c_ulong = 0x2000_5501;
+        pub const UI_DEV_DESTROY: c_ulong = 0x2000_5502;
+    }
+    use request::*;
 
     pub const EV_KEY: c_int = 0x01;
     pub const EV_REL: c_int = 0x02;
@@ -1665,7 +1686,7 @@ mod mouce {
             let fd = self.uinput_file.as_raw_fd();
             unsafe {
                 // Destroy the device, the file is closed automatically by the File module
-                ioctl(fd, UI_DEV_DESTROY as c_ulong);
+                ioctl(fd, UI_DEV_DESTROY);
             }
         }
     }
