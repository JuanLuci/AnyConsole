// SPDX-License-Identifier: MIT
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.kotlin.android)
}

android {
    namespace = "com.anyconsole.core.api"
    compileSdk = 36
    ndkVersion = "28.2.13676358"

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

    sourceSets["main"].jniLibs.srcDir(layout.buildDirectory.dir("rustJniLibs"))
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

// libanyconsole_ipc.so (runtime/ipc) ships inside the AAR, so the shell and
// every core that depends on core-api get the lib without any setup.
val runtimeDir = rootProject.file("runtime")
val rustOut = layout.buildDirectory.dir("rustJniLibs")

val cargoBuild = tasks.register<Exec>("cargoBuild") {
    description = "Builds runtime/ipc for arm64-v8a with cargo-ndk"
    workingDir = runtimeDir
    environment("ANDROID_NDK_HOME", android.ndkDirectory.absolutePath)
    commandLine(
        "cargo", "ndk",
        "--target", "arm64-v8a",
        "--platform", "29",
        "--output-dir", rustOut.get().asFile.absolutePath,
        "build", "--release", "--package", "anyconsole-ipc",
    )
    inputs.dir(runtimeDir.resolve("ipc/src"))
    inputs.files(runtimeDir.resolve("Cargo.toml"), runtimeDir.resolve("ipc/Cargo.toml"))
    outputs.dir(rustOut)
    // cargo-ndk copies every .so it finds in target/, including another
    // workspace package's; two modules with the same lib break the merge.
    doLast {
        rustOut.get().asFile.walk()
            .filter { it.isFile && it.name.endsWith(".so") && it.name != "libanyconsole_ipc.so" }
            .forEach { it.delete() }
    }
}

tasks.named("preBuild") {
    dependsOn(cargoBuild)
}
