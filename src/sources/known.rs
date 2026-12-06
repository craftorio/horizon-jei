//! What the data files do not say: work stations, drops made in code, mobs' placements, special notes.

pub(super) const WORK_STATIONS: [(&str, &str); 13] = [
    ("armorer", "blast_furnace"),
    ("butcher", "smoker"),
    ("cartographer", "cartography_table"),
    ("cleric", "brewing_stand"),
    ("farmer", "composter"),
    ("fisherman", "barrel"),
    ("fletcher", "fletching_table"),
    ("leatherworker", "cauldron"),
    ("librarian", "lectern"),
    ("mason", "stonecutter"),
    ("shepherd", "loom"),
    ("toolsmith", "smithing_table"),
    ("weaponsmith", "grindstone"),
];

pub(super) const CODE_DROPS: &[(&str, &str, &str)] = &[
    ("minecraft:nether_star", "minecraft:wither", "Wither: always, x1"),
    (
        "minecraft:music_disc_11",
        "minecraft:creeper",
        "Creeper killed by a skeleton or bogged",
    ),
    (
        "minecraft:music_disc_13",
        "minecraft:creeper",
        "Creeper killed by a skeleton or bogged",
    ),
    (
        "minecraft:music_disc_blocks",
        "minecraft:creeper",
        "Creeper killed by a skeleton or bogged",
    ),
    (
        "minecraft:music_disc_cat",
        "minecraft:creeper",
        "Creeper killed by a skeleton or bogged",
    ),
    (
        "minecraft:music_disc_chirp",
        "minecraft:creeper",
        "Creeper killed by a skeleton or bogged",
    ),
    (
        "minecraft:music_disc_far",
        "minecraft:creeper",
        "Creeper killed by a skeleton or bogged",
    ),
    (
        "minecraft:music_disc_mall",
        "minecraft:creeper",
        "Creeper killed by a skeleton or bogged",
    ),
    (
        "minecraft:music_disc_mellohi",
        "minecraft:creeper",
        "Creeper killed by a skeleton or bogged",
    ),
    (
        "minecraft:music_disc_stal",
        "minecraft:creeper",
        "Creeper killed by a skeleton or bogged",
    ),
    (
        "minecraft:music_disc_strad",
        "minecraft:creeper",
        "Creeper killed by a skeleton or bogged",
    ),
    (
        "minecraft:music_disc_wait",
        "minecraft:creeper",
        "Creeper killed by a skeleton or bogged",
    ),
    (
        "minecraft:music_disc_ward",
        "minecraft:creeper",
        "Creeper killed by a skeleton or bogged",
    ),
];

/// Where the game places the mobs no biome spawns and no structure's spawn overrides name: the structures whose
/// pieces or spawners put them there, and the other ways vanilla makes them.
pub(super) const PLACED: &[(&str, &str)] = &[
    ("minecraft:shulker", "in End Cities"),
    ("minecraft:elder_guardian", "in Ocean Monuments"),
    ("minecraft:evoker", "in Woodland Mansions; raids"),
    ("minecraft:vindicator", "in Woodland Mansions; raids"),
    ("minecraft:piglin_brute", "in Bastion Remnants"),
    ("minecraft:breeze", "from Trial Spawners in Trial Chambers"),
    ("minecraft:allay", "caged in Pillager Outposts, Woodland Mansions"),
    ("minecraft:iron_golem", "in Villages; built, or called by villagers"),
    ("minecraft:villager", "in Villages"),
    (
        "minecraft:zombie_villager",
        "in Igloos, abandoned Villages; zombies infect villagers",
    ),
    ("minecraft:warden", "summoned by Sculk Shriekers in Ancient Cities"),
    ("minecraft:ender_dragon", "in The End"),
    ("minecraft:wither", "built from soul sand and wither skulls"),
    ("minecraft:snow_golem", "built from snow and a carved pumpkin"),
    ("minecraft:creaking", "from a Creaking Heart at night"),
    (
        "minecraft:silverfish",
        "from infested blocks and spawners in Strongholds",
    ),
    ("minecraft:cave_spider", "from spawners in Mineshafts"),
    ("minecraft:blaze", "in Nether Fortresses"),
    ("minecraft:wandering_trader", "near players, with trader llamas"),
    ("minecraft:trader_llama", "with wandering traders"),
    ("minecraft:skeleton_horse", "skeleton trap lightning in thunderstorms"),
    ("minecraft:illusioner", "commands only"),
    ("minecraft:giant", "commands only"),
];

pub(super) const SPECIAL: &[(&str, &str)] = &[
    ("minecraft:blue_egg", "Laid by cold chickens."),
    ("minecraft:brown_egg", "Laid by warm chickens."),
    (
        "minecraft:budding_amethyst",
        "Lines amethyst geodes; breaks to nothing, so it can't be collected in survival.",
    ),
    (
        "minecraft:chorus_plant",
        "Grows on end stone in the End Highlands; breaks into chorus fruit, so only creative mode holds it.",
    ),
    (
        "minecraft:dirt_path",
        "Use a shovel on dirt or grass; Silk Touch keeps it.",
    ),
    ("minecraft:farmland", "Use a hoe on dirt or grass; Silk Touch keeps it."),
    (
        "minecraft:frogspawn",
        "Laid by frogs on water; can't be collected in survival.",
    ),
    ("minecraft:flow_pottery_sherd", "From decorated pots in Trial Chambers."),
    (
        "minecraft:guster_pottery_sherd",
        "From decorated pots in Trial Chambers.",
    ),
    (
        "minecraft:scrape_pottery_sherd",
        "From decorated pots in Trial Chambers.",
    ),
    (
        "minecraft:infested_chiseled_stone_bricks",
        "Generated in strongholds; turns to a silverfish when broken, so only creative mode holds it.",
    ),
    (
        "minecraft:infested_cobblestone",
        "Generated in igloos and woodland mansions; can't be collected in survival.",
    ),
    (
        "minecraft:infested_cracked_stone_bricks",
        "Generated in strongholds; can't be collected in survival.",
    ),
    (
        "minecraft:infested_mossy_stone_bricks",
        "Generated in strongholds; can't be collected in survival.",
    ),
    (
        "minecraft:infested_stone_bricks",
        "Generated in strongholds; can't be collected in survival.",
    ),
    (
        "minecraft:infested_stone",
        "Generated in mountains; can't be collected in survival.",
    ),
    (
        "minecraft:infested_deepslate",
        "Generated in deep mountains; can't be collected in survival.",
    ),
    (
        "minecraft:reinforced_deepslate",
        "Around the Ancient City's center; can't be collected in survival.",
    ),
    (
        "minecraft:spawner",
        "Dungeons, strongholds, mineshafts, fortresses and bastions; can't be collected in survival.",
    ),
    (
        "minecraft:trial_spawner",
        "Trial Chambers; can't be collected in survival.",
    ),
    ("minecraft:vault", "Trial Chambers; can't be collected in survival."),
    ("minecraft:sulfur_cube_bucket", "Use a water bucket on a sulfur cube."),
    (
        "minecraft:suspicious_gravel",
        "Trail ruins and cold ocean ruins; only creative mode holds it. Use a brush for its loot.",
    ),
    (
        "minecraft:suspicious_sand",
        "Desert wells, pyramids and warm ocean ruins; only creative mode holds it. Use a brush for its loot.",
    ),
    ("minecraft:water_bucket", "Use a bucket on a water source."),
    ("minecraft:lava_bucket", "Use a bucket on a lava source."),
    ("minecraft:milk_bucket", "Use a bucket on a cow, goat or mooshroom."),
    ("minecraft:powder_snow_bucket", "Use a bucket on powder snow."),
    ("minecraft:cod_bucket", "Use a water bucket on a cod."),
    ("minecraft:salmon_bucket", "Use a water bucket on a salmon."),
    ("minecraft:pufferfish_bucket", "Use a water bucket on a pufferfish."),
    (
        "minecraft:tropical_fish_bucket",
        "Use a water bucket on a tropical fish.",
    ),
    ("minecraft:axolotl_bucket", "Use a water bucket on an axolotl."),
    ("minecraft:tadpole_bucket", "Use a water bucket on a tadpole."),
    ("minecraft:glass_bottle", "Crafted, or dropped by witches."),
    (
        "minecraft:honey_bottle",
        "Use a glass bottle on a full bee nest or beehive.",
    ),
    (
        "minecraft:dragon_breath",
        "Use a glass bottle in the Ender Dragon's breath.",
    ),
    (
        "minecraft:dragon_egg",
        "Appears on the exit portal after the first Ender Dragon kill.",
    ),
    ("minecraft:elytra", "In an item frame on End Ships, in End Cities."),
    (
        "minecraft:ominous_bottle",
        "Dropped by raid captains; found in ominous trial vaults.",
    ),
    (
        "minecraft:experience_bottle",
        "Clerics sell them; also found in chests.",
    ),
    (
        "minecraft:filled_map",
        "Use an empty map; cartographers sell explorer maps.",
    ),
    ("minecraft:written_book", "Sign a book and quill."),
    ("minecraft:firework_star", "Crafted with gunpowder and dye."),
    (
        "minecraft:player_head",
        "Dropped by a player killed by a charged creeper.",
    ),
    ("minecraft:command_block", "Creative mode only, with /give."),
    ("minecraft:chain_command_block", "Creative mode only, with /give."),
    ("minecraft:repeating_command_block", "Creative mode only, with /give."),
    ("minecraft:command_block_minecart", "Creative mode only, with /give."),
    ("minecraft:barrier", "Creative mode only, with /give."),
    ("minecraft:light", "Creative mode only, with /give."),
    ("minecraft:structure_block", "Creative mode only, with /give."),
    ("minecraft:structure_void", "Creative mode only, with /give."),
    ("minecraft:jigsaw", "Creative mode only, with /give."),
    ("minecraft:debug_stick", "Creative mode only, with /give."),
    ("minecraft:knowledge_book", "Creative mode only, with /give."),
    ("minecraft:test_block", "Creative mode only, with /give."),
    ("minecraft:test_instance_block", "Creative mode only, with /give."),
];
