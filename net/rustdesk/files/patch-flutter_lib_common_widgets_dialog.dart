flutter: adapt to Flutter 3.50

--- flutter/lib/common/widgets/dialog.dart.orig	2026-12-27 13:26:03 UTC
+++ flutter/lib/common/widgets/dialog.dart
@@ -546,6 +546,7 @@ class DialogTextField extends StatelessWidget {
                 obscureText: obscureText,
                 keyboardType: keyboardType,
                 inputFormatters: inputFormatters,
+                selectAllOnFocus: isDesktop ? false : null,
                 maxLength: maxLength,
               ),
               if (errorText != null)
