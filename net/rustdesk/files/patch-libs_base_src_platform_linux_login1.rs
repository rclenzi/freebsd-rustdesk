freebsd: replace loginctl and /proc

--- libs/base/src/platform/linux/login1.rs.orig	2026-12-27 13:26:03 UTC
+++ libs/base/src/platform/linux/login1.rs
@@ -0,0 +1,228 @@
+//! A `loginctl` stand-in for FreeBSD.
+//!
+//! FreeBSD has no systemd, but ConsoleKit2 implements the logind D-Bus API.
+//! Answer the queries RustDesk makes in the format `loginctl` prints, so that
+//! the callers can stay the same.
+
+use dbus::{
+    arg::{PropMap, RefArg},
+    blocking::{stdintf::org_freedesktop_dbus::Properties, Connection},
+    Path,
+};
+use std::{
+    io,
+    os::unix::process::ExitStatusExt,
+    process::{ExitStatus, Output},
+    time::Duration,
+};
+
+const TIMEOUT: Duration = Duration::from_secs(2);
+const LOGIN1: &str = "org.freedesktop.login1";
+const LOGIN1_PATH: &str = "/org/freedesktop/login1";
+const LOGIN1_SESSION: &str = "org.freedesktop.login1.Session";
+const CONSOLEKIT: &str = "org.freedesktop.ConsoleKit";
+const CONSOLEKIT_SESSION: &str = "org.freedesktop.ConsoleKit.Session";
+
+/// The session ID, UID, user name, seat and object path.
+type Session = (String, u32, String, String, Path<'static>);
+
+#[derive(Debug, PartialEq)]
+enum Query<'a> {
+    ListSessions,
+    /// No properties means all of them.
+    ShowSession {
+        id: &'a str,
+        properties: Vec<&'a str>,
+    },
+}
+
+/// Runs a `loginctl` command line, less the command name.
+pub(super) fn run(args: &[&str]) -> io::Result<Output> {
+    let stdout = match parse(args)? {
+        Query::ListSessions => format_sessions(&list_sessions(&connect()?)?),
+        Query::ShowSession { id, properties } => {
+            format_properties(&session_properties(id)?, &properties)
+        }
+    };
+    Ok(Output {
+        status: ExitStatus::from_raw(0),
+        stdout: stdout.into_bytes(),
+        stderr: Vec::new(),
+    })
+}
+
+fn parse<'a>(args: &[&'a str]) -> io::Result<Query<'a>> {
+    let unsupported = || {
+        io::Error::new(
+            io::ErrorKind::InvalidInput,
+            format!("unsupported loginctl arguments: {args:?}"),
+        )
+    };
+    let Some((command, rest)) = args.split_first() else {
+        return Ok(Query::ListSessions);
+    };
+    if *command != "show-session" {
+        return Err(unsupported());
+    }
+
+    let mut id = None;
+    let mut properties = Vec::new();
+    let mut rest = rest.iter();
+    while let Some(arg) = rest.next() {
+        if *arg == "-p" {
+            properties.push(*rest.next().ok_or_else(unsupported)?);
+        } else if let Some(name) = arg.strip_prefix("--property=") {
+            properties.push(name);
+        } else if *arg != "--all" && *arg != "--" {
+            id = Some(*arg);
+        }
+    }
+    Ok(Query::ShowSession {
+        id: id.ok_or_else(unsupported)?,
+        properties,
+    })
+}
+
+fn format_sessions(sessions: &[Session]) -> String {
+    sessions
+        .iter()
+        .map(|(id, uid, user, seat, _)| format!("{id} {uid} {user} {seat}\n"))
+        .collect()
+}
+
+fn format_properties(values: &[(&str, String)], wanted: &[&str]) -> String {
+    values
+        .iter()
+        .filter(|(name, _)| wanted.is_empty() || wanted.contains(name))
+        .map(|(name, value)| format!("{name}={value}\n"))
+        .collect()
+}
+
+fn connect() -> io::Result<Connection> {
+    Connection::new_system().map_err(io::Error::other)
+}
+
+fn list_sessions(connection: &Connection) -> io::Result<Vec<Session>> {
+    let (sessions,): (Vec<Session>,) = connection
+        .with_proxy(LOGIN1, LOGIN1_PATH, TIMEOUT)
+        .method_call("org.freedesktop.login1.Manager", "ListSessions", ())
+        .map_err(io::Error::other)?;
+    Ok(sessions)
+}
+
+fn session_properties(id: &str) -> io::Result<Vec<(&'static str, String)>> {
+    let connection = connect()?;
+    let (_, uid, _, seat, path) = list_sessions(&connection)?
+        .into_iter()
+        .find(|session| session.0 == id)
+        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("no session {id}")))?;
+    let login1 = connection
+        .with_proxy(LOGIN1, path, TIMEOUT)
+        .get_all(LOGIN1_SESSION)
+        .map_err(io::Error::other)?;
+    // ConsoleKit2 has these two only in its own interface.
+    let consolekit = connection
+        .with_proxy(
+            CONSOLEKIT,
+            format!("/org/freedesktop/ConsoleKit/{id}"),
+            TIMEOUT,
+        )
+        .get_all(CONSOLEKIT_SESSION)
+        .unwrap_or_default();
+    let locked = consolekit
+        .get("LockedHint")
+        .and_then(|value| value.0.as_i64())
+        .unwrap_or_default()
+        != 0;
+
+    Ok(vec![
+        ("Id", id.to_owned()),
+        ("User", uid.to_string()),
+        ("Seat", seat),
+        ("Display", string_property(&consolekit, "x11-display")),
+        ("Type", string_property(&login1, "Type")),
+        ("Class", string_property(&login1, "Class")),
+        ("State", string_property(&login1, "State")),
+        ("LockedHint", if locked { "yes" } else { "no" }.to_owned()),
+    ])
+}
+
+fn string_property(properties: &PropMap, name: &str) -> String {
+    properties
+        .get(name)
+        .and_then(|value| value.0.as_str())
+        .unwrap_or_default()
+        .to_owned()
+}
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    #[test]
+    fn no_arguments_list_the_sessions() {
+        assert_eq!(parse(&[]).unwrap(), Query::ListSessions);
+    }
+
+    #[test]
+    fn show_session_accepts_every_form_in_use() {
+        for (args, properties) in [
+            (vec!["show-session", "Session2"], vec![]),
+            (vec!["show-session", "-p", "Type", "Session2"], vec!["Type"]),
+            (
+                vec!["show-session", "Session2", "--property=LockedHint"],
+                vec!["LockedHint"],
+            ),
+            (
+                vec![
+                    "show-session",
+                    "--all",
+                    "-p",
+                    "Id",
+                    "-p",
+                    "User",
+                    "--",
+                    "Session2",
+                ],
+                vec!["Id", "User"],
+            ),
+        ] {
+            assert_eq!(
+                parse(&args).unwrap(),
+                Query::ShowSession {
+                    id: "Session2",
+                    properties
+                }
+            );
+        }
+    }
+
+    #[test]
+    fn unsupported_commands_are_errors() {
+        assert!(parse(&["terminate-session", "Session2"]).is_err());
+        assert!(parse(&["show-session"]).is_err());
+        assert!(parse(&["show-session", "-p"]).is_err());
+    }
+
+    #[test]
+    fn sessions_print_in_loginctl_column_order() {
+        let sessions = [(
+            "Session2".to_owned(),
+            1001,
+            "beastie".to_owned(),
+            "seat0".to_owned(),
+            Path::from("/org/freedesktop/login1/session/Session2"),
+        )];
+        assert_eq!(format_sessions(&sessions), "Session2 1001 beastie seat0\n");
+    }
+
+    #[test]
+    fn only_the_wanted_properties_print() {
+        let values = [("Type", "wayland".to_owned()), ("State", "active".to_owned())];
+        assert_eq!(format_properties(&values, &["Type"]), "Type=wayland\n");
+        assert_eq!(
+            format_properties(&values, &[]),
+            "Type=wayland\nState=active\n"
+        );
+    }
+}
