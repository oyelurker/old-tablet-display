plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "org.oldtabletdisplay.viewer"
    compileSdk = 36
    defaultConfig {
        applicationId = "org.oldtabletdisplay.viewer"
        val preview = providers.gradleProperty("designPreview").isPresent
        if (preview) applicationIdSuffix = ".preview"
        manifestPlaceholders["viewerName"] = if (preview) "Display Preview" else "Old Tablet Display"
        minSdk = 21
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}
