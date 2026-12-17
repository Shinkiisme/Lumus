# JNA looks up its callback and structure classes by reflection, and UniFFI's generated bindings load them by name.
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class uniffi.** { *; }
-dontwarn java.awt.*
-keep class cz.adaptech.tesseract4android.** { *; }
