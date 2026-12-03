package org.wni.slimutils

import net.minecraftforge.fml.common.Mod
import net.minecraftforge.fml.common.event.FMLInitializationEvent
import net.minecraftforge.fml.common.event.FMLPreInitializationEvent

@Mod(
    modid = "slimutils",
    name = "SlimUtils",
    version = "1.0.0",
    acceptedMinecraftVersions = "[1.12.2]"
)
class SlimutilsMod {
    @Mod.EventHandler
    fun preInit(event: FMLPreInitializationEvent) {
        println("[SlimUtils] Pre-Initialization")
    }

    @Mod.EventHandler
    fun init(event: FMLInitializationEvent) {
        println("[SlimUtils] Initialization")
    }
}
