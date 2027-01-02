plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

// Only package ABIs for which both Flutter and the Rust core are available.
val requested = providers.gradleProperty("target-platform").orElse("android-arm64").get().split(",")
val targets = mapOf(
    "android-arm64" to ("arm64-v8a" to "aarch64-linux-android"),
    "android-x64" to ("x86_64" to "x86_64-linux-android"),
).filterKeys { it in requested }.values
require(targets.isNotEmpty()) { "DD Monitor requires android-arm64 or android-x64." }
val minAndroid = 26

android {
    namespace = "io.github.lanpropro.ddmonitor"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "io.github.lanpropro.ddmonitor.flutter"
        minSdk = minAndroid
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    val abis = targets.map { it.first }
    if (splits.abi.isEnable) {
        splits.abi.reset()
        splits.abi.include(*abis.toTypedArray())
    } else {
        defaultConfig.ndk.abiFilters.apply {
            clear()
            addAll(abis)
        }
    }

    // Reuse the actual Android wall. Each entry point supplies its own UI host.
    sourceSets.getByName("main").java.apply {
        srcDir("../../gpui/android")
        (this as org.gradle.api.tasks.util.PatternFilterable).exclude("native/TabletPlatform.java")
    }

    buildTypes {
        release {
            // TODO: Add your own signing config for the release build.
            // Signing with the debug keys for now, so `flutter run --release` works.
            signingConfig = signingConfigs.getByName("debug")
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

dependencies {
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    implementation("androidx.media3:media3-exoplayer:1.9.2")
    implementation("androidx.media3:media3-exoplayer-hls:1.9.2")
}

flutter {
    source = "../.."
}

// Use the same NDK target and 16 KiB ELF alignment as gpui/run.ps1.
// Cargo tracks shared sources; Sync removes stale ABIs when target-platform changes.
val host = when {
    System.getProperty("os.name").startsWith("Windows") -> "windows-x86_64"
    System.getProperty("os.name").startsWith("Mac") -> "darwin-x86_64"
    else -> "linux-x86_64"
}
val exe = if (host.startsWith("windows")) ".exe" else ""
val toolchain = androidComponents.sdkComponents.ndkDirectory.map {
    it.dir("toolchains/llvm/prebuilt/$host/bin").asFile
}
val cargoDir = layout.buildDirectory.dir("rust").get().asFile
for (mode in listOf("debug", "profile", "release")) {
    val title = mode.replaceFirstChar { it.uppercase() }
    val rustMode = if (mode == "debug") "debug" else "release"
    val compilers = targets.map { (abi, triple) ->
        tasks.register<Exec>("cargo$title$abi") {
            workingDir("../../rust")
            commandLine("cargo", "rustc", "--locked", "--lib", "--crate-type", "cdylib",
                "--target", triple, "--target-dir", cargoDir,
                "--profile", if (rustMode == "debug") "dev" else "release",
                "--", "-C", "link-arg=--target=$triple$minAndroid",
                "-C", "link-arg=-Wl,-z,max-page-size=16384")
            doFirst {
                val bin = toolchain.get()
                val suffix = triple.replace('-', '_')
                val clang = bin.resolve("clang$exe")
                environment("CARGO_TARGET_${suffix.uppercase()}_LINKER", clang)
                environment("CC_$suffix", clang)
                environment("CXX_$suffix", bin.resolve("clang++$exe"))
                environment("AR_$suffix", bin.resolve("llvm-ar$exe"))
                environment("CFLAGS_$suffix", "--target=$triple$minAndroid")
                environment("CXXFLAGS_$suffix", "--target=$triple$minAndroid")
            }
        }
    }
    val jni = layout.buildDirectory.dir("generated/rustJni/$mode").get().asFile
    val stage = tasks.register<Sync>("stage${title}Rust") {
        dependsOn(compilers)
        for ((abi, triple) in targets) {
            from(cargoDir.resolve("$triple/$rustMode/libddmonitor_core.so")) { into(abi) }
        }
        into(jni)
    }
    android.sourceSets.getByName(mode).jniLibs.srcDir(jni)
    tasks.matching { it.name == "pre${title}Build" }.configureEach { dependsOn(stage) }
}
