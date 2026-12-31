freebsd: ask ConsoleKit2 for the sessions
freebsd: serve the login screen

--- libs/base/src/platform/linux/consolekit.rs.orig	2026-12-27 13:26:03 UTC
+++ libs/base/src/platform/linux/consolekit.rs
@@ -0,0 +1,482 @@
+//! A `loginctl` stand-in for FreeBSD.
+//!
+//! FreeBSD has no logind: the display managers register their sessions with ConsoleKit2. Answer
+//! the queries RustDesk makes in the format `loginctl` prints, so that the callers can stay the
+//! same.
+
+use super::process;
+use dbus::{
+    arg::{PropMap, RefArg},
+    blocking::{stdintf::org_freedesktop_dbus::Properties, Connection},
+    Path,
+};
+use std::{
+    convert::TryInto,
+    io,
+    os::unix::process::ExitStatusExt,
+    process::{ExitStatus, Output},
+    time::Duration,
+};
+use users::{get_user_by_name, get_user_by_uid};
+
+const TIMEOUT: Duration = Duration::from_secs(2);
+const CONSOLEKIT: &str = "org.freedesktop.ConsoleKit";
+const MANAGER: &str = "org.freedesktop.ConsoleKit.Manager";
+const MANAGER_PATH: &str = "/org/freedesktop/ConsoleKit/Manager";
+const NO_SESSIONS: &str = "org.freedesktop.ConsoleKit.Manager.Error.NoSessions";
+const SESSION: &str = "org.freedesktop.ConsoleKit.Session";
+/// Before the process in the name that the login screen of SDDM has here. ConsoleKit2 has none.
+const SDDM_GREETER: &str = "sddm-greeter-";
+
+#[derive(Debug, Default, PartialEq)]
+struct Session {
+    id: String,
+    uid: u32,
+    seat: String,
+    display: String,
+    kind: String,
+    class: String,
+    state: String,
+    locked: bool,
+    local: bool,
+}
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
+            format_properties(&show_session(&connect()?, id)?, &properties)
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
+        .map(|session| {
+            let user = get_user_by_uid(session.uid)
+                .map(|user| user.name().to_string_lossy().into_owned())
+                .unwrap_or_default();
+            format!("{} {} {user} {}\n", session.id, session.uid, session.seat)
+        })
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
+    // `ListSessions`, like that of logind, is only for root.
+    let answer = connection
+        .with_proxy(CONSOLEKIT, MANAGER_PATH, TIMEOUT)
+        .method_call(MANAGER, "GetSessions", ());
+    let paths: Vec<Path<'static>> = match answer {
+        Ok((paths,)) => paths,
+        // It does not answer with an empty list.
+        Err(err) if err.name() == Some(NO_SESSIONS) => Vec::new(),
+        Err(err) => return Err(io::Error::other(err)),
+    };
+    // A session can end before the answer.
+    let sessions = paths
+        .iter()
+        .filter_map(|path| read_session(connection, path).ok())
+        .collect();
+    Ok(with_greeter(sessions, sddm_greeter))
+}
+
+/// Adds the login screen of SDDM, which does not register it, while no session is on the screen.
+fn with_greeter(
+    mut sessions: Vec<Session>,
+    greeter: impl FnOnce() -> Option<Session>,
+) -> Vec<Session> {
+    let on_screen = |session: &Session| session.state == "active" && !session.seat.is_empty();
+    if !sessions.iter().any(on_screen) {
+        sessions.extend(greeter());
+    }
+    sessions
+}
+
+fn sddm_greeter() -> Option<Session> {
+    let uid = get_user_by_name("sddm")?.uid();
+    let pid = process::owned_pids(Some(uid)).into_iter().find(|&pid| {
+        process::command_line(pid).map_or(false, |command| is_sddm_greeter(&command))
+    })?;
+    let session = Session {
+        id: format!("{SDDM_GREETER}{pid}"),
+        uid,
+        seat: "seat0".to_owned(),
+        display: process::environment_variable(pid, "DISPLAY"),
+        kind: "LoginWindow".to_owned(),
+        class: "greeter".to_owned(),
+        state: "active".to_owned(),
+        locked: false,
+        local: true,
+    };
+    Some(with_known_kind(session))
+}
+
+/// `sddm-greeter`, or `sddm-greeter-qt6`.
+fn is_sddm_greeter(command: &[u8]) -> bool {
+    let program = command.split(|&byte| byte == 0).next().unwrap_or_default();
+    let name = program.rsplit(|&byte| byte == b'/').next();
+    name.unwrap_or_default().starts_with(b"sddm-greeter")
+}
+
+/// As with `loginctl`, no `id` means the session of the caller.
+fn show_session(connection: &Connection, id: &str) -> io::Result<Vec<(&'static str, String)>> {
+    let missing = |kind| io::Error::new(kind, format!("no session {id}"));
+    if id.starts_with(SDDM_GREETER) {
+        return list_sessions(connection)?
+            .into_iter()
+            .find(|session| session.id == id)
+            .map(session_properties)
+            .ok_or_else(|| missing(io::ErrorKind::NotFound));
+    }
+    let path = if id.is_empty() {
+        let (path,): (Path<'static>,) = connection
+            .with_proxy(CONSOLEKIT, MANAGER_PATH, TIMEOUT)
+            .method_call(MANAGER, "GetCurrentSession", ())
+            .map_err(io::Error::other)?;
+        path
+    } else {
+        Path::new(format!("/org/freedesktop/ConsoleKit/{id}"))
+            .map_err(|_| missing(io::ErrorKind::InvalidInput))?
+    };
+    Ok(session_properties(read_session(connection, &path)?))
+}
+
+fn read_session(connection: &Connection, path: &Path<'static>) -> io::Result<Session> {
+    let properties = connection
+        .with_proxy(CONSOLEKIT, path, TIMEOUT)
+        .get_all(SESSION)
+        .map_err(io::Error::other)?;
+    Ok(with_known_kind(parse_session(path, &properties)))
+}
+
+fn with_known_kind(session: Session) -> Session {
+    let kind = session_kind(&session, || has_wayland_programs(session.uid)).to_owned();
+    let class = session_class(&session).to_owned();
+    Session {
+        kind,
+        class,
+        ..session
+    }
+}
+
+/// `ck-launch-session`, which SDDM and people at a terminal use, does not tell the type, and
+/// LightDM only that it is a login screen.
+fn session_kind(session: &Session, wayland: impl FnOnce() -> bool) -> &str {
+    match session.kind.as_str() {
+        "unspecified" | "LoginWindow" => {
+            if !session.display.is_empty() {
+                "x11"
+            } else if wayland() {
+                "wayland"
+            } else {
+                "unspecified"
+            }
+        }
+        kind => kind,
+    }
+}
+
+fn session_class(session: &Session) -> &str {
+    match session.kind.as_str() {
+        "LoginWindow" => "greeter",
+        _ => &session.class,
+    }
+}
+
+/// Only root and the user can tell.
+fn has_wayland_programs(uid: u32) -> bool {
+    process::owned_pids(Some(uid)).into_iter().any(|pid| {
+        process::environment_variable(pid, "XDG_SESSION_TYPE") == "wayland"
+            || !process::environment_variable(pid, "WAYLAND_DISPLAY").is_empty()
+    })
+}
+
+fn parse_session(path: &str, properties: &PropMap) -> Session {
+    let value = |name: &str| properties.get(name).map(|value| &value.0);
+    let text = |name: &str| {
+        value(name)
+            .and_then(|value| value.as_str())
+            .unwrap_or_default()
+            .to_owned()
+    };
+    let flag = |name: &str| value(name).and_then(|value| value.as_i64()) == Some(1);
+    Session {
+        id: path.rsplit('/').next().unwrap_or_default().to_owned(),
+        // Nobody has the last number: chown(2) takes it for no user.
+        uid: value("unix-user")
+            .and_then(|uid| uid.as_u64())
+            .and_then(|uid| uid.try_into().ok())
+            .unwrap_or(u32::MAX),
+        // The name and the path of the seat.
+        seat: value("Seat")
+            .and_then(|seat| seat.as_iter()?.next()?.as_str().map(str::to_owned))
+            .unwrap_or_default(),
+        display: text("x11-display"),
+        kind: text("session-type"),
+        class: text("session-class"),
+        state: text("session-state"),
+        locked: flag("LockedHint"),
+        local: flag("is-local"),
+    }
+}
+
+fn session_properties(session: Session) -> Vec<(&'static str, String)> {
+    let answer = |yes: bool| if yes { "yes" } else { "no" }.to_owned();
+    vec![
+        ("Id", session.id),
+        ("User", session.uid.to_string()),
+        ("Seat", session.seat),
+        ("Display", session.display),
+        ("Remote", answer(!session.local)),
+        ("Type", session.kind),
+        ("Class", session.class),
+        ("State", session.state),
+        ("LockedHint", answer(session.locked)),
+    ]
+}
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+    use dbus::arg::Variant;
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
+    fn properties() -> PropMap {
+        let mut properties = PropMap::new();
+        let mut set = |name: &str, value: Box<dyn RefArg>| {
+            properties.insert(name.to_owned(), Variant(value));
+        };
+        set("unix-user", Box::new(65534u32));
+        let seat = Path::from("/org/freedesktop/ConsoleKit/seat0");
+        set("Seat", Box::new(("seat0".to_owned(), seat)));
+        set("x11-display", Box::new(":0".to_owned()));
+        set("session-type", Box::new("x11".to_owned()));
+        set("session-class", Box::new("user".to_owned()));
+        set("session-state", Box::new("active".to_owned()));
+        set("LockedHint", Box::new(true));
+        set("is-local", Box::new(true));
+        properties
+    }
+
+    #[test]
+    fn a_session_has_what_consolekit_tells() {
+        let session = parse_session("/org/freedesktop/ConsoleKit/Session2", &properties());
+        assert_eq!(
+            format_properties(&session_properties(session), &[]),
+            "Id=Session2\nUser=65534\nSeat=seat0\nDisplay=:0\nRemote=no\nType=x11\nClass=user\n\
+             State=active\nLockedHint=yes\n"
+        );
+    }
+
+    #[test]
+    fn a_session_without_properties_is_of_nobody_and_not_local() {
+        let session = parse_session("/org/freedesktop/ConsoleKit/Session2", &PropMap::new());
+        assert_eq!(
+            session,
+            Session {
+                id: "Session2".to_owned(),
+                uid: u32::MAX,
+                ..Default::default()
+            }
+        );
+    }
+
+    #[test]
+    fn a_session_opened_without_a_type_has_that_of_its_programs() {
+        for (kind, display, wayland, expected) in [
+            ("wayland", "", false, "wayland"),
+            ("x11", ":0", true, "x11"),
+            ("unspecified", ":0", true, "x11"),
+            ("unspecified", "", true, "wayland"),
+            ("unspecified", "", false, "unspecified"),
+            ("LoginWindow", ":0", false, "x11"),
+            ("LoginWindow", "", true, "wayland"),
+        ] {
+            let session = Session {
+                kind: kind.to_owned(),
+                display: display.to_owned(),
+                ..Default::default()
+            };
+            assert_eq!(session_kind(&session, || wayland), expected);
+        }
+    }
+
+    #[test]
+    fn a_login_window_is_a_greeter() {
+        for (kind, class, expected) in [
+            ("LoginWindow", "user", "greeter"),
+            ("x11", "greeter", "greeter"),
+            ("x11", "user", "user"),
+        ] {
+            let session = Session {
+                kind: kind.to_owned(),
+                class: class.to_owned(),
+                ..Default::default()
+            };
+            assert_eq!(session_class(&session), expected);
+        }
+    }
+
+    #[test]
+    fn the_greeter_of_sddm_counts_without_an_active_session() {
+        let session = |id: &str, seat: &str, state: &str| Session {
+            id: id.to_owned(),
+            seat: seat.to_owned(),
+            state: state.to_owned(),
+            ..Default::default()
+        };
+        let ids = |sessions: Vec<Session>| {
+            with_greeter(sessions, || Some(session("greeter", "seat0", "active")))
+                .into_iter()
+                .map(|session| session.id)
+                .collect::<Vec<_>>()
+        };
+        assert_eq!(ids(vec![]), ["greeter"]);
+        assert_eq!(ids(vec![session("1", "seat0", "active")]), ["1"]);
+        // Somebody chose to switch the user.
+        assert_eq!(ids(vec![session("1", "seat0", "online")]), ["1", "greeter"]);
+        // Of somebody who came through ssh(1).
+        assert_eq!(ids(vec![session("1", "", "active")]), ["1", "greeter"]);
+        assert_eq!(with_greeter(vec![], || None), []);
+    }
+
+    #[test]
+    fn finds_the_program_of_the_greeter() {
+        for (command, expected) in [
+            ("/usr/local/bin/sddm-greeter-qt6\0--socket\0/tmp/x\0", true),
+            ("/usr/local/bin/sddm-greeter\0", true),
+            ("sddm-greeter", true),
+            (
+                "/usr/local/libexec/sddm-helper\0--start\0/usr/local/bin/sddm-greeter\0",
+                false,
+            ),
+            ("", false),
+        ] {
+            assert_eq!(is_sddm_greeter(command.as_bytes()), expected, "{command}");
+        }
+    }
+
+    #[test]
+    fn sessions_print_in_loginctl_column_order() {
+        let sessions = [parse_session("/Session2", &properties())];
+        assert_eq!(format_sessions(&sessions), "Session2 65534 nobody seat0\n");
+    }
+
+    #[test]
+    fn only_the_wanted_properties_print() {
+        let values = [
+            ("Type", "wayland".to_owned()),
+            ("State", "active".to_owned()),
+        ];
+        assert_eq!(format_properties(&values, &["Type"]), "Type=wayland\n");
+        assert_eq!(
+            format_properties(&values, &[]),
+            "Type=wayland\nState=active\n"
+        );
+    }
+}
