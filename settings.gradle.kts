pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "AnyConsole"

include(":core-api")
include(":shell")
include(":libretro-host")
include(":cores:testpattern")
include(":cores:mgba")
include(":cores:fceumm")
include(":cores:pcsx")
include(":cores:bsnes")
