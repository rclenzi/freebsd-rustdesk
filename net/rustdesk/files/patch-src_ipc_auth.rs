freebsd: replace loginctl and /proc

--- src/ipc/auth.rs.orig	2026-12-27 13:26:03 UTC
+++ src/ipc/auth.rs
@@ -269,6 +269,59 @@ fn peer_pid_from_fd(fd: RawFd) -> Option<u32> {
     }
 }
 
+/// The credentials of the process that connected the other end of a socket.
+#[cfg(target_os = "freebsd")]
+struct PeerCred {
+    uid: libc::uid_t,
+    pid: libc::pid_t,
+}
+
+#[cfg(target_os = "freebsd")]
+fn peer_cred_from_fd(fd: RawFd) -> Option<PeerCred> {
+    const XU_NGROUPS: usize = 16;
+    const XUCRED_VERSION: libc::c_uint = 0;
+
+    /// `struct xucred` of <sys/ucred.h>. The one of the libc crate has no `cr_pid` by default.
+    #[repr(C)]
+    struct Xucred {
+        cr_version: libc::c_uint,
+        cr_uid: libc::uid_t,
+        cr_ngroups: libc::c_short,
+        cr_groups: [libc::gid_t; XU_NGROUPS],
+        cr_pid: XucredPid,
+    }
+
+    #[repr(C)]
+    union XucredPid {
+        pid: libc::pid_t,
+        reserved: *mut libc::c_void,
+    }
+
+    // SAFETY: all fields are integers or a pointer, for which zero is a valid value.
+    let mut cred: Xucred = unsafe { std::mem::zeroed() };
+    let size = std::mem::size_of::<Xucred>() as libc::socklen_t;
+    let mut len = size;
+    // SAFETY: `cred` is writable for the `len` bytes it is announced with.
+    let rc = unsafe {
+        libc::getsockopt(
+            fd,
+            0, // SOL_LOCAL
+            libc::LOCAL_PEERCRED,
+            &mut cred as *mut _ as *mut libc::c_void,
+            &mut len,
+        )
+    };
+    if rc != 0 || len != size || cred.cr_version != XUCRED_VERSION {
+        return None;
+    }
+    Some(PeerCred {
+        uid: cred.cr_uid,
+        // SAFETY: the kernel sets this member of the union, zero when the pid is not known.
+        pid: unsafe { cred.cr_pid.pid },
+    })
+}
+
+#[cfg(not(target_os = "freebsd"))]
 #[cfg(any(target_os = "linux", target_os = "freebsd"))]
 #[inline]
 fn peer_cred_from_fd(fd: RawFd) -> Option<libc::ucred> {
@@ -308,13 +361,8 @@ fn current_exe_canonical_path() -> ResultType<PathBuf> {
 #[cfg(any(target_os = "linux", target_os = "freebsd"))]
 #[inline]
 fn peer_exe_canonical_path_by_pid(peer_pid: u32) -> ResultType<PathBuf> {
-    let proc_exe = PathBuf::from(format!("/proc/{peer_pid}/exe"));
-    let peer_exe = fs::read_link(&proc_exe).map_err(|err| {
-        anyhow::anyhow!(
-            "Failed to read peer executable link '{}': {}",
-            proc_exe.display(),
-            err
-        )
+    let peer_exe = crate::platform::linux::process::executable(peer_pid).map_err(|err| {
+        anyhow::anyhow!("Failed to find the executable of peer process {peer_pid}: {err}")
     })?;
     fs::canonicalize(&peer_exe).map_err(|err| {
         anyhow::anyhow!(
@@ -904,6 +952,31 @@ impl ConnectionTmpl<parity_tokio_ipc::Connection> {
 
 #[cfg(test)]
 mod tests {
+    #[test]
+    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
+    fn test_peer_credentials_of_a_connected_socket() {
+        use std::os::unix::{
+            io::AsRawFd,
+            net::{UnixListener, UnixStream},
+        };
+
+        let path = std::env::temp_dir().join(format!("rustdesk-peer-{}.sock", std::process::id()));
+        std::fs::remove_file(&path).ok();
+        let listener = UnixListener::bind(&path).unwrap();
+        let _client = UnixStream::connect(&path).unwrap();
+        let (server, _) = listener.accept().unwrap();
+        std::fs::remove_file(&path).unwrap();
+
+        let fd = server.as_raw_fd();
+        assert_eq!(
+            super::peer_uid_from_fd(fd),
+            Some(unsafe { hbb_common::libc::getuid() })
+        );
+        assert_eq!(super::peer_pid_from_fd(fd), Some(std::process::id()));
+        // A listening socket has no peer.
+        assert_eq!(super::peer_pid_from_fd(listener.as_raw_fd()), None);
+    }
+
     #[test]
     fn service_client_requires_a_root_server() {
         assert!(super::verify_service_uid(Some(0)).is_ok());
