// SPDX-License-Identifier: MIT
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
}

android {
    namespace = "com.anyconsole.core.armsx2"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.anyconsole.core.armsx2"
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

// libarmsx2_libretro.so is not checked in: it comes from build-core.ps1 (libretro buildbot recipe).
val coreSo = file("src/main/jniLibs/arm64-v8a/libarmsx2_libretro.so")
tasks.named("preBuild") {
    doFirst {
        check(coreSo.exists()) { "Falta $coreSo. Rode cores/armsx2/build-core.ps1 antes." }
    }
}

// The ARMSX2 resources folder (shaders, GameIndex.yaml, fonts) also comes from build-core.ps1.
val systemAssets = file("src/main/assets/system/pcsx2/resources")
tasks.named("preBuild") {
    doFirst {
        check(systemAssets.isDirectory) { "Falta $systemAssets. Rode cores/armsx2/build-core.ps1 antes." }
    }
}
