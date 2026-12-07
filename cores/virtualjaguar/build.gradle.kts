// SPDX-License-Identifier: MIT
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
}

android {
    namespace = "com.anyconsole.core.virtualjaguar"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.anyconsole.core.virtualjaguar"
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

// O libvirtualjaguar_libretro.so não é versionado: sai do build-core.ps1 (ndk-build do buildbot do libretro).
val coreSo = file("src/main/jniLibs/arm64-v8a/libvirtualjaguar_libretro.so")
tasks.named("preBuild") {
    doFirst {
        check(coreSo.exists()) { "Falta $coreSo. Rode cores/virtualjaguar/build-core.ps1 antes." }
    }
}
