// SPDX-License-Identifier: MIT
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
}

android {
    namespace = "com.anyconsole.core.handy"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.anyconsole.core.handy"
        minSdk = 29
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        ndk {
            abiFilters += "arm64-v8a"
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    implementation(project(":libretro-host"))
}

// libhandy_libretro.so is not checked in: it comes from build-core.ps1 (libretro buildbot's ndk-build).
val coreSo = file("src/main/jniLibs/arm64-v8a/libhandy_libretro.so")
tasks.named("preBuild") {
    doFirst {
        check(coreSo.exists()) { "Falta $coreSo. Rode cores/handy/build-core.ps1 antes." }
    }
}
