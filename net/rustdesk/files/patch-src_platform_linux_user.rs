freebsd: run as a system service
freebsd: give the D-Bus of the session to its server
freebsd: find the X authorization of any desktop

--- src/platform/linux/user.rs.orig	2026-12-27 13:26:03 UTC
+++ src/platform/linux/user.rs
@@ -0,0 +1,212 @@
+//! Programs that the service starts as the user of the session.
+
+use super::{get_active_user_id_name, process, sleep_millis, ResultType};
+use hbb_common::{
+    bail, libc,
+    users::{get_user_by_uid, os::unix::UserExt, User},
+};
+use std::{
+    ffi::{CStr, CString, OsStr},
+    io,
+    os::unix::{ffi::OsStrExt, process::CommandExt},
+    process::{Child, Command},
+};
+
+pub fn run_as_user<I, K, V>(
+    arg: Vec<&str>,
+    user: Option<(String, String)>,
+    envs: I,
+) -> ResultType<Option<Child>>
+where
+    I: IntoIterator<Item = (K, V)>,
+    K: AsRef<OsStr>,
+    V: AsRef<OsStr>,
+{
+    let (uid, _) = match user {
+        Some(id_name) => id_name,
+        None => get_active_user_id_name(),
+    };
+    let Some(user) = uid.parse().ok().and_then(get_user_by_uid) else {
+        bail!("No valid uid");
+    };
+    let mut command = command_as(&user, std::env::current_exe()?)?;
+    Ok(Some(command.args(arg).envs(envs).spawn()?))
+}
+
+/// The value of `name` in the newest program of `uid` on `display` with one that `accept` takes,
+/// empty without any.
+pub(super) fn session_variable(
+    uid: &str,
+    display: &str,
+    name: &str,
+    accept: impl Fn(&str) -> bool,
+) -> String {
+    let Ok(uid) = uid.parse() else {
+        return String::new();
+    };
+    // `:0` and `:0.0` are the same.
+    let same_display = |other: &str| other.trim_end_matches(".0") == display.trim_end_matches(".0");
+    // The session can still be starting.
+    for _ in 0..10 {
+        let mut pids = process::owned_pids(Some(uid));
+        // Some programs outlive their session.
+        pids.sort_unstable_by(|a, b| b.cmp(a));
+        let value = pids
+            .into_iter()
+            .filter(|&pid| same_display(&process::environment_variable(pid, "DISPLAY")))
+            .map(|pid| process::environment_variable(pid, name))
+            .find(|value| !value.is_empty() && accept(value));
+        if let Some(value) = value {
+            return value;
+        }
+        sleep_millis(300);
+    }
+    String::new()
+}
+
+/// Runs `program` with the credentials and the directories of `user`, and otherwise with the
+/// environment of this process, like `sudo -E -u`, which is not part of FreeBSD.
+fn command_as(user: &User, program: impl AsRef<OsStr>) -> io::Result<Command> {
+    let name = CString::new(user.name().as_bytes())?;
+    let (uid, gid) = (user.uid(), user.primary_group_id());
+    let groups = groups_of(&name, gid)?;
+
+    let mut command = Command::new(program);
+    command
+        .env("HOME", user.home_dir())
+        .env("LOGNAME", user.name())
+        .env("SHELL", user.shell())
+        .env("USER", user.name())
+        .env("XDG_RUNTIME_DIR", process::runtime_directory(uid));
+    // SAFETY: the closure only makes system calls, which are safe between fork(2) and execve(2).
+    unsafe {
+        command.pre_exec(move || {
+            // The login name belongs to the session: a new one keeps that of the service.
+            succeeded(libc::setsid())?;
+            succeeded(libc::setlogin(name.as_ptr()))?;
+            succeeded(libc::setgroups(
+                groups.len() as libc::c_int,
+                groups.as_ptr(),
+            ))?;
+            succeeded(libc::setgid(gid))?;
+            succeeded(libc::setuid(uid))
+        });
+    }
+    Ok(command)
+}
+
+/// The groups of a user, `gid` included. `users::get_user_groups` cannot be used: it adds the
+/// group 0, `wheel`, to those of everybody.
+fn groups_of(name: &CStr, gid: libc::gid_t) -> io::Result<Vec<libc::gid_t>> {
+    // SAFETY: sysconf(3) only returns a number.
+    let limit = unsafe { libc::sysconf(libc::_SC_NGROUPS_MAX) }.max(0) + 1;
+    let mut count = limit as libc::c_int;
+    let mut groups = vec![gid; limit as usize];
+    // SAFETY: `name` ends with a NUL and `groups` has room for `count` groups.
+    succeeded(unsafe { libc::getgrouplist(name.as_ptr(), gid, groups.as_mut_ptr(), &mut count) })?;
+    groups.truncate(count as usize);
+    Ok(groups)
+}
+
+fn succeeded(status: libc::c_int) -> io::Result<()> {
+    if status < 0 {
+        Err(io::Error::last_os_error())
+    } else {
+        Ok(())
+    }
+}
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+    use hbb_common::users::{get_current_uid, get_user_by_name};
+    use std::collections::BTreeSet;
+
+    fn output(command: &mut Command) -> String {
+        let output = command.output().expect("the command must run");
+        assert!(output.status.success(), "{output:?}");
+        String::from_utf8(output.stdout).unwrap().trim().to_owned()
+    }
+
+    fn ids(list: &str) -> BTreeSet<libc::gid_t> {
+        list.split_whitespace()
+            .map(|id| id.parse().unwrap())
+            .collect()
+    }
+
+    #[test]
+    fn lists_the_groups_that_the_system_lists() {
+        for name in ["root", "nobody", "operator"] {
+            let user = get_user_by_name(name).unwrap();
+            let groups = groups_of(&CString::new(name).unwrap(), user.primary_group_id()).unwrap();
+            let expected = ids(&output(Command::new("id").args(["-G", name])));
+            assert_eq!(BTreeSet::from_iter(groups), expected, "{name}");
+        }
+    }
+
+    #[test]
+    fn finds_what_the_programs_of_the_display_have() {
+        let start = |display: &str, value: &str| {
+            Command::new("sleep")
+                .arg("30")
+                .env("DISPLAY", display)
+                .env("RUSTDESK_SESSION_TEST", value)
+                .spawn()
+                .unwrap()
+        };
+        let programs = [
+            start(":4321.0", "wanted"),
+            start(":4321", "refused"),
+            start(":4322", "other"),
+        ];
+        let uid = get_current_uid().to_string();
+        let find = |uid: &str, display: &str| {
+            session_variable(uid, display, "RUSTDESK_SESSION_TEST", |value| {
+                value != "refused"
+            })
+        };
+        assert_eq!(find(&uid, ":4321"), "wanted");
+        assert_eq!(find(&uid, ":4322.0"), "other");
+        assert_eq!(find(&uid, ":4323"), "");
+        assert_eq!(find("gdm", ":4321"), "");
+        for mut program in programs {
+            program.kill().unwrap();
+            program.wait().unwrap();
+        }
+    }
+
+    #[test]
+    fn refuses_a_user_that_does_not_exist() {
+        let none: Option<(&str, &str)> = None;
+        for uid in ["", "gdm", "-1", "4294967294"] {
+            let user = Some((uid.to_owned(), String::new()));
+            assert!(run_as_user(vec!["--version"], user, none).is_err(), "{uid}");
+        }
+    }
+
+    /// Only root can become somebody else. The tests of the port run this one with `sudo`.
+    #[test]
+    fn runs_a_command_as_the_user() {
+        if get_current_uid() != 0 {
+            return;
+        }
+        let user = get_user_by_name("nobody").unwrap();
+        let script = "id -u; id -ru; id -G; logname; echo $USER $LOGNAME $HOME $SHELL $KEPT";
+        let result = output(
+            command_as(&user, "/bin/sh")
+                .unwrap()
+                .args(["-c", script])
+                .env("KEPT", "kept"),
+        );
+        assert_eq!(
+            result.lines().collect::<Vec<_>>(),
+            [
+                "65534",
+                "65534",
+                "65534",
+                "nobody",
+                "nobody nobody /nonexistent /usr/sbin/nologin kept"
+            ]
+        );
+    }
+}
