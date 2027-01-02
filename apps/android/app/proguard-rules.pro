# Crash reports select app frames by package, even after minification.
-keeppackagenames io.lumus.android

# JNA looks up its callback and structure classes by reflection, and UniFFI's generated bindings load them by name.
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class uniffi.** { *; }
-dontwarn java.awt.*
-keep class cz.adaptech.tesseract4android.** { *; }
-keep class com.googlecode.tesseract.android.** { *; }
-keep class com.googlecode.leptonica.android.** { *; }
