import java.io.FileInputStream
import java.util.Properties

plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

// Release signing key, never in the repo. key.properties (git-ignored) or
// the file named by RAFAGA_ANDROID_KEY_PROPERTIES holds storeFile,
// storePassword, keyAlias and keyPassword; storeFile is best kept outside
// the repo too. Without it, release builds use the debug key, so CI and
// contributors can still build; scripts/release-android.sh refuses those.
val keyProperties = Properties().apply {
    val path = System.getenv("RAFAGA_ANDROID_KEY_PROPERTIES")
        ?: rootProject.file("key.properties").path
    val file = file(path)
    if (file.exists()) FileInputStream(file).use { load(it) }
}
val hasReleaseKey = keyProperties.getProperty("storeFile") != null

android {
    namespace = "dev.davidmenendez.rafaga"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "dev.davidmenendez.rafaga"
        // Android 8: notification channels and the MediaStore APIs we use.
        minSdk = 26
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    // plan.md: `github` (APK on GitHub Releases, self-update) and `play`
    // (Google Play: no self-update, no YouTube).
    flavorDimensions += "store"
    productFlavors {
        create("github") {
            dimension = "store"
            applicationIdSuffix = ".github"
        }
        create("play") {
            dimension = "store"
        }
    }

    signingConfigs {
        if (hasReleaseKey) {
            create("release") {
                storeFile = file(keyProperties.getProperty("storeFile"))
                storePassword = keyProperties.getProperty("storePassword")
                keyAlias = keyProperties.getProperty("keyAlias")
                keyPassword = keyProperties.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.getByName(if (hasReleaseKey) "release" else "debug")
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}

// The Kotlin component must match the Rust crate exactly, so its version is
// read from the workspace's Cargo.lock.
val rustlsAndroidVersion: String = run {
    val lines = rootProject.file("../../../Cargo.lock").readLines()
    val at = lines.indexOfFirst { it.trim() == "name = \"rustls-platform-verifier-android\"" }
    require(at >= 0) { "rustls-platform-verifier-android not in Cargo.lock" }
    lines[at + 1].substringAfter('"').substringBefore('"')
}

dependencies {
    implementation("org.rustls:rustls-platform-verifier:$rustlsAndroidVersion")
    // FileProvider, for the notification's Open action.
    implementation("androidx.core:core:1.17.0")
}
