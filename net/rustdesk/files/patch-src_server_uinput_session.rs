freebsd: ask ConsoleKit2 for the sessions

--- src/server/uinput/session.rs.orig	2026-12-27 13:26:03 UTC
+++ src/server/uinput/session.rs
@@ -1,4 +1,5 @@
 use crate::ipc::{self, Data};
+#[cfg(not(target_os = "freebsd"))]
 use dbus::{
     blocking::{
         stdintf::org_freedesktop_dbus::{Properties, PropertiesPropertiesChanged},
@@ -7,9 +8,11 @@ use dbus::{
     message::{MessageType, SignalArgs},
     Message, Path,
 };
+#[cfg(not(target_os = "freebsd"))]
+use hbb_common::bail;
 use hbb_common::{
     anyhow::ensure,
-    bail, log,
+    log,
     tokio::{self, sync::watch},
     ResultType,
 };
@@ -20,10 +23,20 @@ use std::{
     time::Duration,
 };
 
+#[cfg(target_os = "freebsd")]
+mod consolekit;
+#[cfg(target_os = "freebsd")]
+use consolekit::listen_for_seat_changes;
+
+#[cfg(not(target_os = "freebsd"))]
 const LOGIN1: &str = "org.freedesktop.login1";
+#[cfg(not(target_os = "freebsd"))]
 const MANAGER_PATH: &str = "/org/freedesktop/login1";
+#[cfg(not(target_os = "freebsd"))]
 const SEAT_PATH: &str = "/org/freedesktop/login1/seat/seat0";
+#[cfg(not(target_os = "freebsd"))]
 const SEAT_INTERFACE: &str = "org.freedesktop.login1.Seat";
+#[cfg(not(target_os = "freebsd"))]
 const ACTIVE_SESSION: &str = "ActiveSession";
 const BUS_DAEMON: &str = "org.freedesktop.DBus";
 const BUS_TIMEOUT: Duration = Duration::from_secs(2);
@@ -90,6 +103,7 @@ fn monitor_seat(state: &watch::Sender<Seat>) {
     }
 }
 
+#[cfg(not(target_os = "freebsd"))]
 fn listen_for_seat_changes(state: &watch::Sender<Seat>) -> ResultType<()> {
     let bus = Bus::new_system()?;
     let daemon = bus.with_proxy(BUS_DAEMON, "/org/freedesktop/DBus", BUS_TIMEOUT);
@@ -116,6 +130,7 @@ fn listen_for_seat_changes(state: &watch::Sender<Seat>) -> ResultType<()> {
     Ok(())
 }
 
+#[cfg(not(target_os = "freebsd"))]
 fn seat_changed(msg: &Message, owner: &str) -> ResultType<bool> {
     if msg.msg_type() != MessageType::Signal {
         return Ok(false);
@@ -152,6 +167,7 @@ fn seat_changed(msg: &Message, owner: &str) -> ResultType<bool> {
     }
 }
 
+#[cfg(not(target_os = "freebsd"))]
 fn current_seat(bus: &Bus, owner: &str) -> ResultType<Seat> {
     let seat = bus.with_proxy(owner, SEAT_PATH, BUS_TIMEOUT);
     match seat.get::<(String, Path<'static>)>(SEAT_INTERFACE, ACTIVE_SESSION) {
