plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "io.lumus.android"
    // Compose 2026.12 needs API 37.1 to compile against.
    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }
    ndkVersion = "30.0.16248370"

    defaultConfig {
        applicationId = "io.lumus.android"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        // The Rust core is built for these two only.
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }
    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
    }
    sourceSets {
        getByName("main") {
            kotlin.directories.add(layout.buildDirectory.dir("generated/rust/kotlin").get().asFile.path)
            jniLibs.directories.add(layout.buildDirectory.dir("generated/rust/jniLibs").get().asFile.path)
        }
    }
}

// The Rust core in ../core reuses the desktop sources, so rebuild when either changes.
val core = rootProject.file("core")
val coreInputs = files(core.resolve("src"), core.resolve("Cargo.toml"), core.resolve("Cargo.lock"), rootProject.file("../desktop/src"))
val ndkDir = androidComponents.sdkComponents.ndkDirectory

val buildRustCore = tasks.register<Exec>("buildRustCore") {
    val out = layout.buildDirectory.dir("generated/rust/jniLibs")
    inputs.files(coreInputs)
    outputs.dir(out)
    workingDir = core
    doFirst { environment("ANDROID_NDK_HOME", ndkDir.get().asFile.path) }
    commandLine("cargo", "ndk", "-t", "arm64-v8a", "-t", "x86_64", "-P", "26", "-o", out.get().asFile.path, "build", "--release")
}
// Bindings come from a host build: the Android libraries are stripped of UniFFI metadata.
val bindRustCore = tasks.register<Exec>("bindRustCore") {
    val out = layout.buildDirectory.dir("generated/rust/kotlin")
    inputs.files(coreInputs)
    outputs.dir(out)
    workingDir = core
    commandLine(
        "sh", "-c",
        "cargo build -q --lib && cargo run -q --features uniffi/cli --bin uniffi-bindgen -- generate --no-format " +
            "--library target/debug/liblumus_core.so --language kotlin --out-dir \"$1\"",
        "sh", out.get().asFile.path,
    )
}
tasks.named("preBuild") { dependsOn(buildRustCore, bindRustCore) }

dependencies {
    val compose = platform("androidx.compose:compose-bom:2026.12.00")
    implementation(compose)
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-tooling-preview")
    debugImplementation("androidx.compose.ui:ui-tooling")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.core:core-ktx:1.20.0")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.11.1")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.1")
    implementation("androidx.work:work-runtime-ktx:2.12.0")
    // Origin-checked messages from the Portal page script, as the desktop's web view checks them.
    implementation("com.google.android.gms:play-services-auth:21.4.0")
    implementation("androidx.webkit:webkit:1.18.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    implementation("net.java.dev.jna:jna:5.19.1@aar")
    implementation("cz.adaptech.tesseract4android:tesseract4android:4.9.0")
    testImplementation("junit:junit:4.13.2")
}
