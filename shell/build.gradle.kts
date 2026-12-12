import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "com.anyconsole.shell"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.anyconsole"
        minSdk = 29
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
    }

    // play: distributed through the Play Store (Turnip driver imported by the user).
    // github: downloads cores and drivers from the releases on its own.
    flavorDimensions += "distribution"
    productFlavors {
        create("play") {
            dimension = "distribution"
            // Play doesn't allow downloading code: cores only through the APK plugins.
            buildConfigField("boolean", "RUNTIME_CORES", "false")
            buildConfigField("String", "CORE_CATALOG_URL", "\"\"")
        }
        create("github") {
            dimension = "distribution"
            applicationIdSuffix = ".github"
            versionNameSuffix = "-github"
            // Cores downloaded from the releases, running in the app's :core process.
            buildConfigField("boolean", "RUNTIME_CORES", "true")
            buildConfigField(
                "String",
                "CORE_CATALOG_URL",
                // The core packages live in their own repository, apart from the app; the newest
                // release there is the catalog (the .zip files sit next to catalog.json).
                "\"https://github.com/emucore-works/cores/releases/latest/download/catalog.json\"",
            )
        }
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
        buildConfig = true
    }

    // android:localeConfig, the app's languages in Android 13's "App languages",
    // made from the values-xx folders (res/resources.properties names the default one).
    androidResources {
        generateLocaleConfig = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    implementation(project(":core-api"))
    // .zip and .7z in "Add"; xz decodes the LZMA/LZMA2 inside .7z.
    implementation(libs.commons.compress)
    implementation(libs.xz)
    // .rar (RAR4 and RAR5) in "Add": junrar, plain Java under the UnRAR license (and slf4j-api, MIT).
    // The UnRAR license isn't GPL compatible: junrar stays in this module (see LICENSE.md).
    implementation(libs.junrar)
    // The libretro adapter (MPL 2.0) for the GitHub build's core service.
    "githubImplementation"(project(":libretro-host"))

    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)

    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.material3)
    implementation(libs.compose.ui.tooling.preview)
    debugImplementation(libs.compose.ui.tooling)

    testImplementation(libs.junit)
    // Android's org.json is only a stub in JVM tests.
    testImplementation(libs.json)
}
