freebsd: ask ConsoleKit2 for the sessions

--- src/server/uinput/session/consolekit.rs.orig	2026-12-27 13:26:03 UTC
+++ src/server/uinput/session/consolekit.rs
@@ -0,0 +1,116 @@
+//! The active session of the seat on FreeBSD, which has ConsoleKit2 and no logind.
+
+use super::{Seat, BUS_DAEMON, BUS_TIMEOUT};
+use dbus::{blocking::Connection as Bus, message::MessageType, Message, Path};
+use hbb_common::{bail, tokio::sync::watch, ResultType};
+use std::time::Duration;
+
+const CONSOLEKIT: &str = "org.freedesktop.ConsoleKit";
+const SEAT_PATH: &str = "/org/freedesktop/ConsoleKit/seat0";
+const SEAT_INTERFACE: &str = "org.freedesktop.ConsoleKit.Seat";
+const SESSION_INTERFACE: &str = "org.freedesktop.ConsoleKit.Session";
+const SETTLE_TIME: Duration = Duration::from_millis(100);
+const NO_ACTIVE_SESSION: &str = "org.freedesktop.ConsoleKit.Seat.Error.NoActiveSession";
+
+pub(super) fn listen_for_seat_changes(state: &watch::Sender<Seat>) -> ResultType<()> {
+    let bus = Bus::new_system()?;
+    let daemon = bus.with_proxy(BUS_DAEMON, "/org/freedesktop/DBus", BUS_TIMEOUT);
+    bus.add_match_no_cb(&format!(
+        "type='signal',sender='{BUS_DAEMON}',interface='{BUS_DAEMON}',member='NameOwnerChanged',arg0='{CONSOLEKIT}'"
+    ))?;
+    let (owner,): (String,) = daemon.method_call(BUS_DAEMON, "GetNameOwner", (CONSOLEKIT,))?;
+    bus.add_match_no_cb(&format!(
+        "type='signal',sender='{owner}',path='{SEAT_PATH}',interface='{SEAT_INTERFACE}',member='ActiveSessionChanged'"
+    ))?;
+    // The seat does not tell when it is left without a session, for example with a text console.
+    bus.add_match_no_cb(&format!(
+        "type='signal',sender='{owner}',interface='{SESSION_INTERFACE}',member='ActiveChanged'"
+    ))?;
+    state.send_replace(current_seat(&bus, &owner)?);
+    while !state.is_closed() {
+        if let Some(msg) = bus.channel().blocking_pop_message(BUS_TIMEOUT)? {
+            if seat_changed(&msg, &owner)? {
+                // Revoke before asking which session is now active.
+                state.send_replace(Seat::Changing);
+                // One change sends several signals.
+                while let Some(msg) = bus.channel().blocking_pop_message(SETTLE_TIME)? {
+                    seat_changed(&msg, &owner)?;
+                }
+                state.send_replace(current_seat(&bus, &owner)?);
+            }
+        }
+    }
+    Ok(())
+}
+
+fn seat_changed(msg: &Message, owner: &str) -> ResultType<bool> {
+    if msg.msg_type() != MessageType::Signal {
+        return Ok(false);
+    }
+    let (interface, member) = (msg.interface(), msg.member());
+    let signal = (
+        interface.as_deref().unwrap_or_default(),
+        member.as_deref().unwrap_or_default(),
+    );
+    match msg.sender().as_deref() {
+        Some(BUS_DAEMON)
+            if signal == (BUS_DAEMON, "NameOwnerChanged")
+                && msg.get2::<&str, &str>() == (Some(CONSOLEKIT), Some(owner)) =>
+        {
+            bail!("ConsoleKit owner changed")
+        }
+        // A directed signal can reach this connection without matching the bus subscription.
+        Some(sender) if sender == owner => {
+            Ok(is_change(msg.path().as_deref().unwrap_or_default(), signal))
+        }
+        _ => Ok(false),
+    }
+}
+
+fn is_change(path: &str, signal: (&str, &str)) -> bool {
+    signal == (SESSION_INTERFACE, "ActiveChanged")
+        || (path == SEAT_PATH && signal == (SEAT_INTERFACE, "ActiveSessionChanged"))
+}
+
+fn current_seat(bus: &Bus, owner: &str) -> ResultType<Seat> {
+    let seat = bus.with_proxy(owner, SEAT_PATH, BUS_TIMEOUT);
+    let session: Result<(Path<'static>,), _> =
+        seat.method_call(SEAT_INTERFACE, "GetActiveSession", ());
+    match session {
+        Ok((path,)) => match path.rsplit('/').next() {
+            Some(sid) if !sid.is_empty() => return Ok(Seat::Seat0(sid.to_owned())),
+            _ => {}
+        },
+        Err(err) if err.name() == Some(NO_ACTIVE_SESSION) => {}
+        Err(err) => return Err(err.into()),
+    }
+    // Mirror the desktop service's graphical-session selection on machines without an active seat0.
+    let sid = base::platform::linux::get_values_of_seat0_with_gdm_wayland(&[0]);
+    Ok(Seat::Fallback(sid.into_iter().next().unwrap_or_default()))
+}
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    #[test]
+    fn follows_the_seat_and_the_sessions() {
+        let session = "/org/freedesktop/ConsoleKit/Session2";
+        assert!(is_change(
+            SEAT_PATH,
+            (SEAT_INTERFACE, "ActiveSessionChanged")
+        ));
+        assert!(is_change(session, (SESSION_INTERFACE, "ActiveChanged")));
+    }
+
+    #[test]
+    fn ignores_other_seats_and_signals() {
+        let other = "/org/freedesktop/ConsoleKit/Seat2";
+        assert!(!is_change(other, (SEAT_INTERFACE, "ActiveSessionChanged")));
+        assert!(!is_change(SEAT_PATH, (SEAT_INTERFACE, "SessionAdded")));
+        assert!(!is_change(
+            SEAT_PATH,
+            (SESSION_INTERFACE, "IdleHintChanged")
+        ));
+    }
+}
