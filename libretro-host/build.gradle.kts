// SPDX-License-Identifier: MIT
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.kotlin.android)
}

android {
    namespace = "com.anyconsole.retro"
    compileSdk = 36
    ndkVersion = "28.2.13676358"

    defaultConfig {
        minSdk = 29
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

dependencies {
    api(project(":core-api"))
}

// libanyconsole_retro.so (runtime/retro): o adaptador inteiro, em Rust.
val runtimeDir = rootProject.file("runtime")
val rustOut = layout.buildDirectory.dir("rustJniLibs")

val cargoBuild = tasks.register<Exec>("cargoBuild") {
    description = "Compila runtime/retro pra arm64-v8a com cargo-ndk"
    workingDir = runtimeDir
    environment("ANDROID_NDK_HOME", android.ndkDirectory.absolutePath)
    commandLine(
        "cargo", "ndk",
        "--target", "arm64-v8a",
        "--platform", "29",
        "--output-dir", rustOut.get().asFile.absolutePath,
        "build", "--release", "--package", "anyconsole-retro",
    )
    inputs.dir(runtimeDir.resolve("retro/src"))
    inputs.dir(runtimeDir.resolve("ipc/src"))
    inputs.files(
        runtimeDir.resolve("Cargo.toml"),
        runtimeDir.resolve("retro/Cargo.toml"),
        runtimeDir.resolve("ipc/Cargo.toml"),
    )
    outputs.dir(rustOut)
    // O cargo-ndk copia todo .so que achar em target/, inclusive o de outro
    // pacote do workspace; dois módulos com a mesma lib quebram o merge.
    doLast {
        rustOut.get().asFile.walk()
            .filter { it.isFile && it.name.endsWith(".so") && it.name != "libanyconsole_retro.so" }
            .forEach { it.delete() }
    }
}

tasks.named("preBuild") {
    dependsOn(cargoBuild)
}
