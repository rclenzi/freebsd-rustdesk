freebsd: probe FUSE mounts without /proc

--- libs/clipboard/src/platform/unix/fuse/mod.rs.orig	2026-12-27 13:26:03 UTC
+++ libs/clipboard/src/platform/unix/fuse/mod.rs
@@ -269,6 +269,11 @@ fn inspect_mount_point_state(mount_point: &Path) -> MountPointState {
     if ensure_mount_point_path_is_safe(mount_point).is_err() {
         return MountPointState::Unknown;
     }
+    probe_mount_point(mount_point)
+}
+
+#[cfg(not(target_os = "freebsd"))]
+fn probe_mount_point(mount_point: &Path) -> MountPointState {
     inspect_mount_point_state_with(
         mount_point,
         std::fs::metadata(mount_point),
@@ -276,6 +281,36 @@ fn inspect_mount_point_state(mount_point: &Path) -> MountPointState {
     )
 }
 
+/// FreeBSD has no mountinfo, but a mount point is on another device than its parent directory.
+#[cfg(target_os = "freebsd")]
+fn probe_mount_point(mount_point: &Path) -> MountPointState {
+    use std::os::unix::fs::MetadataExt;
+
+    let identity = |path: &Path| std::fs::metadata(path).map(|m| (m.dev(), m.nlink()));
+    let parent = mount_point.parent().unwrap_or(mount_point);
+    match (identity(mount_point), identity(parent)) {
+        (Ok(root), Ok((parent_device, _))) => classify_mount_point(root, parent_device),
+        (Err(e), _) if e.kind() == io::ErrorKind::NotFound => MountPointState::NotMounted,
+        (Err(e), _) | (_, Err(e)) => {
+            log::warn!("failed to inspect FUSE mount {:?}: {:?}", mount_point, e);
+            MountPointState::Unknown
+        }
+    }
+}
+
+/// When the daemon of a FUSE mount is gone, stat(2) of its root does not fail with ENOTCONN as on
+/// Linux.  The attributes are zeroed, for umount(8) to still find the mount point.
+#[cfg(target_os = "freebsd")]
+fn classify_mount_point((device, links): (u64, u64), parent_device: u64) -> MountPointState {
+    if links == 0 {
+        MountPointState::StaleMount
+    } else if device == parent_device {
+        MountPointState::NotMounted
+    } else {
+        MountPointState::HealthyMount
+    }
+}
+
 fn validate_mount_state_after_stale_cleanup(
     mount_point: &Path,
     mount_state: MountPointState,
@@ -306,6 +341,7 @@ fn validate_mount_state_after_stale_cleanup(
     }
 }
 
+#[cfg(any(test, not(target_os = "freebsd")))]
 fn inspect_mount_point_state_with<T>(
     mount_point: &Path,
     metadata_result: io::Result<T>,
@@ -334,6 +370,7 @@ fn inspect_mount_point_state_with<T>(
     }
 }
 
+#[cfg(any(test, not(target_os = "freebsd")))]
 fn is_mount_point_listed_in_mountinfo(mount_point: &Path, mountinfo: &str) -> bool {
     let mount_point = mount_point.to_string_lossy();
     mountinfo.lines().any(|line| {
@@ -386,12 +423,7 @@ fn unmount_fuse_mount_point(mount_point: &Path) {
         );
         return;
     }
-    if inspect_mount_point_state_with(
-        mount_point,
-        std::fs::metadata(mount_point),
-        std::fs::read_to_string("/proc/self/mountinfo"),
-    ) == MountPointState::NotMounted
-    {
+    if probe_mount_point(mount_point) == MountPointState::NotMounted {
         return;
     }
     for (program, args) in unmount_command_candidates() {
@@ -405,6 +437,12 @@ fn unmount_fuse_mount_point(mount_point: &Path) {
     );
 }
 
+#[cfg(target_os = "freebsd")]
+fn unmount_command_candidates() -> [(&'static str, &'static [&'static str]); 1] {
+    [("/sbin/umount", &["-f"])]
+}
+
+#[cfg(not(target_os = "freebsd"))]
 fn unmount_command_candidates() -> [(&'static str, &'static [&'static str]); 3] {
     [
         ("fusermount3", &["-uz"]),
@@ -553,4 +591,73 @@ mod tests {
 
         let _ = fs::remove_dir_all(&base);
     }
+
+    #[test]
+    #[cfg(target_os = "freebsd")]
+    fn classifies_mount_point_state_from_attributes() {
+        assert_eq!(classify_mount_point((7, 1), 3), MountPointState::HealthyMount);
+        assert_eq!(classify_mount_point((3, 2), 3), MountPointState::NotMounted);
+        assert_eq!(classify_mount_point((0, 0), 3), MountPointState::StaleMount);
+    }
+
+    #[test]
+    #[cfg(target_os = "freebsd")]
+    fn probes_directories_that_are_not_mount_points() {
+        let base = std::env::temp_dir().join(format!(
+            "rustdesk-fuse-probe-test-{}-{}",
+            std::process::id(),
+            line!()
+        ));
+        fs::create_dir_all(&base).unwrap();
+
+        assert_eq!(probe_mount_point(&base), MountPointState::NotMounted);
+        assert_eq!(
+            probe_mount_point(&base.join("missing")),
+            MountPointState::NotMounted
+        );
+        assert_eq!(
+            probe_mount_point(Path::new("/dev")),
+            MountPointState::HealthyMount
+        );
+
+        let _ = fs::remove_dir_all(&base);
+    }
+
+    /// Mounts and leaves a mount without daemon behind, as after a crash.
+    #[test]
+    #[cfg(target_os = "freebsd")]
+    #[ignore = "needs fusefs(4) and the permission to mount"]
+    fn recovers_a_mount_whose_daemon_is_gone() {
+        const CRASH: &str = "RUSTDESK_TEST_FUSE_CRASH";
+
+        let mount_point = PathBuf::from(FUSE_MOUNT_POINT_CLIENT.as_str());
+        if std::env::var_os(CRASH).is_some() {
+            init_fuse_context(true).unwrap();
+            // The kernel waits for a daemon that never answered.
+            fs::read_dir(&mount_point).unwrap();
+            // Not exit(3): nothing must be unmounted.
+            unsafe { libc::_exit(0) };
+        }
+
+        let status = std::process::Command::new(std::env::current_exe().unwrap())
+            .args(["--ignored", "recovers_a_mount_whose_daemon_is_gone"])
+            .env(CRASH, "1")
+            .status()
+            .unwrap();
+        assert!(status.success());
+        assert_eq!(probe_mount_point(&mount_point), MountPointState::StaleMount);
+
+        init_fuse_context(true).unwrap();
+        assert_eq!(
+            probe_mount_point(&mount_point),
+            MountPointState::HealthyMount
+        );
+        assert_eq!(fs::read_dir(&mount_point).unwrap().count(), 0);
+
+        // The mount must go away even while something uses it.
+        let user = fs::File::open(&mount_point).unwrap();
+        uninit_fuse_context(true);
+        assert_eq!(probe_mount_point(&mount_point), MountPointState::NotMounted);
+        drop(user);
+    }
 }
