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
include(":cores:clownmdemu")
include(":cores:ngp")
include(":cores:wswan")
include(":cores:vb")
include(":cores:handy")
include(":cores:prosystem")
include(":cores:virtualjaguar")
include(":cores:pcfx")
include(":cores:neocd")
include(":cores:gearcoleco")
include(":cores:pokemini")
include(":cores:xenia")
include(":cores:vita3k")
include(":cores:cemu")
include(":cores:rpcs3")
include(":cores:xemu")
