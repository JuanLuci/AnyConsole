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
include(":cores:pcefast")
include(":cores:gearsystem")
include(":cores:stella")
include(":cores:blastem")
include(":cores:sameboy")
include(":cores:nestopia")
include(":cores:melonds")
include(":cores:dosbox")
include(":cores:swanstation")
include(":cores:ppsspp")
include(":cores:flycast")
include(":cores:mupen64plus")
include(":cores:dolphin")
include(":cores:saturn")
include(":cores:lrps2")
include(":cores:play")
include(":cores:yabasanshiro")
include(":cores:mame")
include(":cores:armsx2")
