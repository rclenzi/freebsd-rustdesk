flutter: adapt to Flutter 3.50

--- flutter/lib/desktop/pages/connection_page.dart.orig	2026-12-27 13:26:03 UTC
+++ flutter/lib/desktop/pages/connection_page.dart
@@ -471,6 +471,7 @@ class _ConnectionPageState extends State<ConnectionPage>
                               contentPadding: const EdgeInsets.symmetric(
                                   horizontal: 15, vertical: 13)),
                           controller: fieldTextEditingController,
+                          selectAllOnFocus: isDesktop ? false : null,
                           inputFormatters: [IDTextInputFormatter()],
                           onChanged: (v) {
                             _idController.id = v;
