plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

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

    buildTypes {
        release {
            // Release signing comes with the APK release (Sprint 20); the key
            // stays outside the repo (key.properties and *.jks are ignored).
            signingConfig = signingConfigs.getByName("debug")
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
