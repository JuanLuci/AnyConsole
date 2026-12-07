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

    // play: distribuído pela Play Store (driver Turnip importado pelo usuário).
    // github: baixa cores e drivers sozinho das releases.
    flavorDimensions += "distribution"
    productFlavors {
        create("play") {
            dimension = "distribution"
            // A Play não deixa baixar código: cores só pelos plugins APK.
            buildConfigField("boolean", "RUNTIME_CORES", "false")
            buildConfigField("String", "CORE_CATALOG_URL", "\"\"")
        }
        create("github") {
            dimension = "distribution"
            applicationIdSuffix = ".github"
            versionNameSuffix = "-github"
            // Cores baixados das releases, rodando no processo :core do app.
            buildConfigField("boolean", "RUNTIME_CORES", "true")
            buildConfigField(
                "String",
                "CORE_CATALOG_URL",
                "\"https://github.com/JuanLuci/AnyConsole/releases/download/cores/catalog.json\"",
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
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    implementation(project(":core-api"))
    // .zip e .7z no "Adicionar"; o xz decodifica o LZMA/LZMA2 do .7z.
    implementation(libs.commons.compress)
    implementation(libs.xz)
    // O adaptador libretro (MIT) pro serviço de core da versão GitHub.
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
    // O org.json do Android é só esqueleto nos testes da JVM.
    testImplementation(libs.json)
}
