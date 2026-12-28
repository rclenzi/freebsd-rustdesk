Keep the connection manager open while Wayland asks for permission

--- flutter/lib/models/server_model.dart.orig	2026-12-27 13:26:03 UTC
+++ flutter/lib/models/server_model.dart
@@ -40,6 +40,7 @@ class ServerModel with ChangeNotifier {
   bool _allowNumericOneTimePassword = false;
   String _approveMode = "";
   int _zeroClientLengthCounter = 0;
+  bool _hadClients = false;
 
   late String _emptyIdShow;
   late final IDTextEditingController _serverId;
@@ -166,11 +167,15 @@ class ServerModel with ChangeNotifier {
         } else {
           if (_clients.isEmpty) {
             hideCmWindow();
-            if (_zeroClientLengthCounter++ == 12) {
-              // 6 second
+            // Close after 6 seconds.  On Wayland, the first client only comes
+            // when the user answers the portal: wait 3 minutes more, like the
+            // server does.
+            final waitsForPortal = !_hadClients && bind.mainCurrentIsWayland();
+            if (_zeroClientLengthCounter++ == (waitsForPortal ? 372 : 12)) {
               windowManager.close();
             }
           } else {
+            _hadClients = true;
             _zeroClientLengthCounter = 0;
             if (!hideCm) showCmWindow();
           }
