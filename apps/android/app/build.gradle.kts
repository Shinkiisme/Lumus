import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

val MINIFY = true

// Signed only when LUMUS_KEYSTORE_PROPERTIES names a file with storeFile, storePassword, keyAlias, keyPassword.
val keystore = System.getenv("LUMUS_KEYSTORE_PROPERTIES")?.let { file(it) }?.takeIf { it.isFile }?.let { f ->
    Properties().also { p -> f.inputStream().use { p.load(it) } }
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
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        minSdk = 26
        targetSdk = 36
        versionCode = 28
        versionName = "0.13.1"
    }
    // The Rust core is built for these two only, one APK each.
    splits {
        abi {
            isEnable = true
            reset()
            include("arm64-v8a", "x86_64")
            isUniversalApk = false
        }
    }
    signingConfigs {
        if (keystore != null) create("release") {
            storeFile = file(keystore.getProperty("storeFile"))
            storePassword = keystore.getProperty("storePassword")
            keyAlias = keystore.getProperty("keyAlias")
            keyPassword = keystore.getProperty("keyPassword")
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = MINIFY
            isShrinkResources = MINIFY
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            if (keystore != null) signingConfig = signingConfigs.getByName("release")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    packaging.jniLibs.useLegacyPackaging = true
    buildFeatures {
        compose = true
        buildConfig = true
    }
    sourceSets {
        getByName("main") {
            assets.directories.add(rootProject.file("../desktop/assets/onnx").path)
            kotlin.directories.add(layout.buildDirectory.dir("generated/rust/kotlin").get().asFile.path)
            jniLibs.directories.add(layout.buildDirectory.dir("generated/ort/jniLibs").get().asFile.path)
            jniLibs.directories.add(layout.buildDirectory.dir("generated/rust/jniLibs").get().asFile.path)
        }
    }
}

// Each ABI gets its own versionCode (base * 10 + n) and the file name lumus-android-<version>-<abi>.apk.
val abiCodes = mapOf("arm64-v8a" to 1, "x86_64" to 2)
androidComponents.onVariants { variant ->
    variant.outputs.forEach { output ->
        val abi = output.filters.firstOrNull { it.filterType == com.android.build.api.variant.FilterConfiguration.FilterType.ABI }?.identifier ?: return@forEach
        val base = output.versionCode.get() ?: return@forEach
        output.versionCode.set(base * 10 + abiCodes.getValue(abi))
        (output as com.android.build.api.variant.impl.VariantOutputImpl).outputFileName.set(
            "lumus-android-${output.versionName.get()}-$abi" + if (variant.buildType == "release" && keystore == null) "-unsigned.apk" else ".apk",
        )
    }
}

// The Rust core in ../core reuses the desktop and shared sources, so rebuild when any changes.
val core = rootProject.file("core")
val coreInputs = files(file("build.gradle.kts"), core.resolve("build.rs"), core.resolve("src"), core.resolve("Cargo.toml"), rootProject.file("../../Cargo.toml"), rootProject.file("../../Cargo.lock"),
    rootProject.file("../../.cargo"), rootProject.file("../shared"), rootProject.file("../desktop/src"), rootProject.file("../desktop/vendor/tinyasr"))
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
    mustRunAfter(buildRustCore)
    val out = layout.buildDirectory.dir("generated/rust/kotlin")
    val lib = System.mapLibraryName("lumus_core")
    inputs.files(coreInputs)
    outputs.dir(out)
    workingDir = core
    commandLine(
        "sh", "-c",
        "cargo build -q --lib && cargo run -q --features uniffi/cli --bin uniffi-bindgen -- generate --no-format " +
            "--library \"${'$'}{CARGO_TARGET_DIR:-../../desktop/target}/debug/$lib\" --language kotlin --out-dir \"$1\"",
        "sh", out.get().asFile.path,
    )
}
val stageCommandRuntime = tasks.register<Exec>("stageCommandRuntime") {
    val script = rootProject.file("../../scripts/command/runtime.py")
    val out = layout.buildDirectory.dir("generated/ort/jniLibs")
    inputs.files(script, rootProject.file("../desktop/onnx-runtime.lock.json"))
    outputs.dir(out)
    commandLine("python3", script.absolutePath, "--target", "android", "--out", out.get().asFile.path)
}
tasks.named("preBuild") { dependsOn(buildRustCore, bindRustCore, stageCommandRuntime) }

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
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}
