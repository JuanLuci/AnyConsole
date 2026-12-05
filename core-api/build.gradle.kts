// SPDX-License-Identifier: MIT
plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "com.anyconsole.core.api"
    compileSdk = 36

    defaultConfig {
        minSdk = 29
    }

    buildFeatures {
        aidl = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
