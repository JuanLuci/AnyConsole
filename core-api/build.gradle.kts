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

// libanyconsole_ipc.so (runtime/ipc) vai junto no AAR, então o shell e todo
// core que depende do core-api recebem a lib sem configurar nada.
val runtimeDir = rootProject.file("runtime")
val rustOut = layout.buildDirectory.dir("rustJniLibs")

val cargoBuild = tasks.register<Exec>("cargoBuild") {
    description = "Compila runtime/ipc pra arm64-v8a com cargo-ndk"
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
    // O cargo-ndk copia todo .so que achar em target/, inclusive o de outro
    // pacote do workspace; dois módulos com a mesma lib quebram o merge.
    doLast {
        rustOut.get().asFile.walk()
            .filter { it.isFile && it.name.endsWith(".so") && it.name != "libanyconsole_ipc.so" }
            .forEach { it.delete() }
    }
}

tasks.named("preBuild") {
    dependsOn(cargoBuild)
}
