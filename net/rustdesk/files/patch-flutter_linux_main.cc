freebsd: find the executable of the runner with sysctl

--- flutter/linux/main.cc.orig	2026-12-27 13:26:03 UTC
+++ flutter/linux/main.cc
@@ -2,6 +2,10 @@
 #include <limits.h>
 #include <stdio.h>
 #include <string.h>
+#ifdef __FreeBSD__
+#include <sys/types.h>
+#include <sys/sysctl.h>
+#endif
 #include <unistd.h>
 #include "my_application.h"
 
@@ -11,15 +15,26 @@ bool gIsConnectionManager = false;
 
 void print_help_install_pkg(const char* so);
 
+static bool get_executable_path(char* path, size_t size) {
+#ifdef __FreeBSD__
+  const int name[] = {CTL_KERN, KERN_PROC, KERN_PROC_PATHNAME, -1};
+  return sysctl(name, sizeof(name) / sizeof(name[0]), path, &size, nullptr,
+                0) == 0;
+#else
+  ssize_t len = readlink("/proc/self/exe", path, size - 1);
+  if (len <= 0 || len >= (ssize_t)(size - 1)) return false;
+  path[len] = '\0';
+  return true;
+#endif
+}
+
 // The bundle keeps the core library at lib/librustdesk.so next to the
 // executable. Resolve that path explicitly instead of relying on the
 // runner's RPATH, which repackaged installs may strip.
 // https://github.com/rustdesk/rustdesk/discussions/14407
 static void* dlopen_bundled_lib() {
   char exe_path[PATH_MAX];
-  ssize_t len = readlink("/proc/self/exe", exe_path, sizeof(exe_path) - 1);
-  if (len <= 0 || len >= (ssize_t)(sizeof(exe_path) - 1)) return nullptr;
-  exe_path[len] = '\0';
+  if (!get_executable_path(exe_path, sizeof(exe_path))) return nullptr;
   char* last_slash = strrchr(exe_path, '/');
   if (last_slash == nullptr) return nullptr;
   *last_slash = '\0';
