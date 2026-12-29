//! Every option of Old Animations, and the three ready-made sets.
use vision_config::{Category, Opt, choice, settings};

choice! {
    pub enum FirstPersonItemPositions {
        V1_7 "v1_7" "1.7",
        V1_8 "v1_8" "1.8+",
        Auto "auto" "Auto",
    }
}
choice! {
    pub enum ThirdPersonItemPositions {
        V1_7 "v1_7" "1.7",
        V1_8 "v1_8" "1.8+",
        Auto "auto" "Auto",
    }
}
choice! {
    pub enum FishingRodVersion {
        V1_7 "v1_7" "1.7 and below",
        V1_8 "v1_8" "1.8",
        V1_13 "v1_13" "1.13",
        Vanilla "vanilla" "Vanilla",
        V1_17 "v1_17" "1.17+",
    }
}
choice! {
    pub enum BlockHitting {
        V1_7 "v1_7" "1.7 (Swing While Using)",
        V1_8 "v1_8" "1.8+ (No Swinging)",
    }
}
choice! {
    pub enum BlockHittingParticles {
        Shown "shown" "Shown (1.7)",
        Hidden "hidden" "Hidden",
    }
}
choice! {
    pub enum EquipAnimationVersion {
        V1_7 "v1_7" "1.7 and below",
        V1_8 "v1_8" "1.8",
        Vanilla "vanilla" "Vanilla",
        Disabled "disabled" "Disabled",
    }
}
choice! {
    pub enum ItemGlint {
        V1_7 "v1_7" "1.7",
        V1_8 "v1_8" "1.8",
        Vanilla "vanilla" "Vanilla",
        V1_15 "v1_15" "1.15+",
    }
}
choice! {
    pub enum ArmorGlint {
        V1_8 "v1_8" "1.8",
        V1_15 "v1_15" "1.15",
        Vanilla "vanilla" "Vanilla",
        V1_19_4 "v1_19_4" "1.19.4+",
    }
}
choice! {
    pub enum PotionGlint {
        V1_7 "v1_7" "1.7",
        V1_8 "v1_8" "1.8",
        Vanilla "vanilla" "Vanilla",
        V1_19_4 "v1_19_4" "1.19.4+",
    }
}
choice! {
    pub enum DroppedItems {
        Flat "flat" "2D",
        Model "model" "3D",
        ModelFacingCamera "model_facing_camera" "3D Facing Camera",
    }
}
choice! {
    pub enum UsingTextureInGUI {
        V1_8 "v1_8" "1.8",
        Vanilla "vanilla" "Vanilla",
        V1_9 "v1_9" "1.9+",
    }
}
choice! {
    pub enum DropSwing {
        V1_8 "v1_8" "1.8",
        Vanilla "vanilla" "Vanilla",
        V1_15 "v1_15" "1.15+",
    }
}
choice! {
    pub enum SwapSwingAnimation {
        V26_2 "v26_2" "26.2",
        Vanilla "vanilla" "Vanilla",
        V26_3 "v26_3" "26.3+",
    }
}
choice! {
    pub enum SneakAnimation {
        V1_7 "v1_7" "1.7 and below",
        V1_8 "v1_8" "1.8",
        V1_13 "v1_13" "1.13",
        Vanilla "vanilla" "Vanilla",
        V1_14 "v1_14" "1.14+",
    }
}
choice! {
    pub enum Unsneak {
        Long "long" "Long Glide (1.7)",
        MatchSneakAnimation "match_sneak_animation" "Match Sneak Animation",
    }
}
choice! {
    pub enum DamageTilt {
        V1_8 "v1_8" "1.8",
        Vanilla "vanilla" "Vanilla",
        V1_19_4 "v1_19_4" "1.19.4+",
    }
}
choice! {
    pub enum SneakEyeHeight {
        V1_8 "v1_8" "1.8",
        Vanilla "vanilla" "Vanilla",
        V1_14 "v1_14" "1.14+",
    }
}
choice! {
    pub enum SneakBobbing {
        V1_21_1 "v1_21_1" "1.21.1 and below",
        V1_21_2 "v1_21_2" "1.21.2+",
        Vanilla "vanilla" "Vanilla",
    }
}
choice! {
    pub enum BackwardsWalking {
        V1_8 "v1_8" "1.8",
        Vanilla "vanilla" "Vanilla",
        V1_12 "v1_12" "1.12+",
    }
}
choice! {
    pub enum HeadRotationInterpolation {
        V1_8 "v1_8" "1.8",
        Vanilla "vanilla" "Vanilla",
        V1_13 "v1_13" "1.13+",
    }
}
choice! {
    pub enum SlimArmPosition {
        V1_8 "v1_8" "1.8",
        Vanilla "vanilla" "Vanilla",
        V1_15 "v1_15" "1.15+",
    }
}
choice! {
    pub enum CapeMovement {
        V1_12 "v1_12" "1.12 and below",
        V1_13 "v1_13" "1.13+",
    }
}
choice! {
    pub enum CameraVersion {
        V1_8 "v1_8" "1.8 and below",
        V1_9ToV1_13_2 "v1_9_to_v1_13_2" "1.9-1.13.2",
        V1_14ToV1_14_3 "v1_14_to_v1_14_3" "1.14-1.14.3",
        Vanilla "vanilla" "Vanilla",
        V1_14_4 "v1_14_4" "1.14.4+",
    }
}
choice! {
    pub enum HeartFlashing {
        V1_7 "v1_7" "1.7 (Only When Hurt)",
        V1_8 "v1_8" "1.8+ (Every Health Change)",
    }
}
choice! {
    pub enum ThirdPersonCrosshair {
        V1_8 "v1_8" "1.8",
        Vanilla "vanilla" "Vanilla",
        V1_9 "v1_9" "1.9+",
    }
}
choice! {
    pub enum InventoryEffects {
        V1_8 "v1_8" "1.8",
        V1_21_10 "v1_21_10" "1.21.10",
        Vanilla "vanilla" "Vanilla",
    }
}
choice! {
    pub enum TabList {
        V1_7 "v1_7" "1.7",
        V1_8 "v1_8" "1.8",
        NoHeads "no_heads" "No Heads",
    }
}
choice! {
    pub enum DebugCrosshair {
        V1_7 "v1_7" "1.7",
        V1_8 "v1_8" "1.8",
        V1_12 "v1_12" "1.12+",
        Vanilla "vanilla" "Vanilla",
    }
}
choice! {
    pub enum ThirdPersonBlockAnimation {
        V1_7 "v1_7" "1.7",
        V1_8 "v1_8" "1.8+",
    }
}
choice! {
    pub enum DamageTint {
        V1_7 "v1_7" "1.7",
        V1_8OrangeMarshall "v1_8_orange_marshall" "1.8 (Orange Marshall)",
        Vanilla "vanilla" "Vanilla",
    }
}
choice! {
    pub enum HitColorArmor {
        Red "red" "Turns Red (1.7)",
        Unchanged "unchanged" "Unchanged (1.8+)",
    }
}
choice! {
    pub enum DamageTintHeldItems {
        ThirdPerson "third_person" "Third Person",
        FirstPerson "first_person" "First Person",
        Both "both" "Both",
        Off "off" "Off",
    }
}
choice! {
    pub enum BlockMiningProgress {
        V1_8 "v1_8" "1.8",
        Vanilla "vanilla" "Vanilla",
        V1_20 "v1_20" "1.20+",
    }
}
choice! {
    pub enum VoidFog {
        Both "both" "Both",
        Particles "particles" "Particles Only",
        Fog "fog" "Fog Only",
        Off "off" "Off",
    }
}
choice! {
    pub enum ViewBobbingTilt {
        V1_8 "v1_8" "1.8",
        Vanilla "vanilla" "Vanilla",
        V1_14 "v1_14" "1.14+",
    }
}
choice! {
    pub enum UseEquipAnimation {
        V1_8 "v1_8" "1.8",
        Vanilla "vanilla" "Vanilla",
        V1_9 "v1_9" "1.9+",
    }
}

settings! {
    pub struct OldAnimations in OLD_ANIMATIONS = ("old_animations", "Old Animations",
        "Brings back how Minecraft 1.7 and 1.8 looked: held items, block hitting, sneaking and more.",
        Category::Render, "enabled", icon = "clock") {
        enabled: bool = false => Opt::switch("Enabled"),
        old_1_7: () = () => Opt::button("Minecraft 1.7", "Use")
            .about("Sets every option to what 1.7 looked like.").at("General", "Ready-made").needs("enabled"),
        old_1_8: () = () => Opt::button("Minecraft 1.8", "Use")
            .about("Sets every option to what 1.8 looked like.").at("General", "Ready-made").needs("enabled"),
        old_now: () = () => Opt::button("Today's Minecraft", "Use")
            .about("Sets every option to what the game looks like without this.").at("General", "Ready-made").needs("enabled"),
        first_person_item_positions: FirstPersonItemPositions = FirstPersonItemPositions::Auto => Opt::dropdown("Held Item Positions (First Person)", FirstPersonItemPositions::CHOICES)
            .about("Where held items, swords and bows sit in first person. Auto uses 1.7 positions unless a resource pack changes the item's position.")
            .at("General", "Position").keywords(&["1.7 animations", "old animations", "1.7 sword", "item position", "held item", "viewmodel", "view model", "hand position"]).needs("enabled"),
        third_person_item_positions: ThirdPersonItemPositions = ThirdPersonItemPositions::Auto => Opt::dropdown("Held Item Positions (Third Person)", ThirdPersonItemPositions::CHOICES)
            .about("Where held items sit in third person. Auto uses 1.7 positions unless a resource pack changes the item's position.")
            .at("General", "Position").keywords(&["1.7 animations", "old animations", "third person sword"]).needs("enabled"),
        fishing_rod_version: FishingRodVersion = FishingRodVersion::V1_7 => Opt::dropdown("Fishing Rod Position", FishingRodVersion::CHOICES)
            .about("Which version's first-person fishing rod position to use.")
            .at("General", "Position").keywords(&["rod position", "1.7 rod"]).needs("enabled"),
        punching_during_usage: BlockHitting = BlockHitting::V1_7 => Opt::dropdown("Block Hitting", BlockHitting::CHOICES)
            .about("Whether you can swing while blocking, eating, drinking or drawing a bow.")
            .at("General", "Interaction").keywords(&["block hit", "blockhit", "block hitting", "1.7 animations", "old animations", "swing while blocking", "swing while eating"]).needs("enabled"),
        punching_during_usage_particles: BlockHittingParticles = BlockHittingParticles::Shown => Opt::dropdown("Block Hitting Particles", BlockHittingParticles::CHOICES)
            .about("Whether block hitting shows block-breaking particles.")
            .at("General", "Interaction").keywords(&["block hit", "blockhit"]).needs("enabled"),
        equip_animation_version: EquipAnimationVersion = EquipAnimationVersion::Vanilla => Opt::dropdown("Item Switch (Equip) Animation", EquipAnimationVersion::CHOICES)
            .about("Which version's item switch animation to use.")
            .at("General", "Interaction").keywords(&["item switch", "swap animation", "re-equip", "reequip"]).needs("enabled"),
        item_glint: ItemGlint = ItemGlint::Vanilla => Opt::dropdown("Item Enchantment Glint", ItemGlint::CHOICES)
            .about("How the enchantment glint looks on items.")
            .at("General", "Items").keywords(&["enchant", "enchantment glint", "shiny"]).needs("enabled"),
        armor_glint: ArmorGlint = ArmorGlint::Vanilla => Opt::dropdown("Armor Enchantment Glint", ArmorGlint::CHOICES)
            .about("How the enchantment glint looks on armor.")
            .at("General", "Items").keywords(&["enchant", "enchantment glint", "shiny armor"]).needs("enabled"),
        potion_glint: PotionGlint = PotionGlint::Vanilla => Opt::dropdown("Potion Enchantment Glint", PotionGlint::CHOICES)
            .about("When potions glint.")
            .at("General", "Items").needs("enabled"),
        dropped_items_2d: DroppedItems = DroppedItems::Model => Opt::dropdown("Dropped Items", DroppedItems::CHOICES)
            .about("2D shows flat sprites that face the camera, like 1.7 on Fast graphics. 3D shows spinning models. 3D Facing Camera shows models that face the camera. Blocks stay 3D.")
            .at("General", "Items").keywords(&["2d items", "flat items", "dropped items", "face camera"]).needs("enabled"),
        using_texture_in_gui: UsingTextureInGUI = UsingTextureInGUI::Vanilla => Opt::dropdown("Bow and Rod Textures in GUIs", UsingTextureInGUI::CHOICES)
            .about("Whether bows and fishing rods show their in-use textures in inventories.")
            .at("General", "Items").needs("enabled"),
        sneak_animation: SneakAnimation = SneakAnimation::Vanilla => Opt::dropdown("Sneak Animation", SneakAnimation::CHOICES)
            .about("Which version's sneaking animation to use.")
            .at("General", "Interaction").keywords(&["smooth sneak", "crouch"]).needs("enabled"),
        longer_unsneak: Unsneak = Unsneak::MatchSneakAnimation => Opt::dropdown("Un-Sneak Animation", Unsneak::CHOICES)
            .about("How standing up from a sneak looks. Long Glide doesn't apply to the 1.8 sneak animation.")
            .at("General", "Interaction").keywords(&["smooth sneak", "crouch"]).needs("enabled"),
        damage_tilt: DamageTilt = DamageTilt::Vanilla => Opt::dropdown("Damage Tilt", DamageTilt::CHOICES)
            .about("Which way the camera tilts when you take damage. 1.8 always tilts the same way, 1.19.4 tilts away from the hit.")
            .at("General", "Interaction").keywords(&["hurt cam", "hurt tilt"]).needs("enabled"),
        camera_version: CameraVersion = CameraVersion::Vanilla => Opt::dropdown("Camera Position", CameraVersion::CHOICES)
            .about("Which version's camera (eye) height to use.")
            .at("General", "Interaction").keywords(&["eye height", "camera height"]).needs("enabled"),
        health_bar_flashing: HeartFlashing = HeartFlashing::V1_8 => Opt::dropdown("Heart Flashing", HeartFlashing::CHOICES)
            .about("When the hearts blink.")
            .at("General", "HUD").keywords(&["heart flash", "health blink"]).needs("enabled"),
        third_person_crosshair: ThirdPersonCrosshair = ThirdPersonCrosshair::Vanilla => Opt::dropdown("Third-Person Crosshair", ThirdPersonCrosshair::CHOICES)
            .about("1.8 shows the crosshair in third person. 1.9 hides it.")
            .at("General", "HUD").needs("enabled"),
        inventory_effects: InventoryEffects = InventoryEffects::Vanilla => Opt::dropdown("Inventory Status-Effects", InventoryEffects::CHOICES)
            .about("1.8 draws status effects left of the inventory. 1.21.10 draws them on the right at a fixed width.")
            .at("General", "HUD").needs("enabled"),
        tab_list_style: TabList = TabList::V1_8 => Opt::dropdown("Tab List Style", TabList::CHOICES)
            .about("How the tab player list looks.")
            .at("General", "HUD").keywords(&["tab list", "player list"]).needs("enabled"),
        debug_crosshair_style: DebugCrosshair = DebugCrosshair::Vanilla => Opt::dropdown("Debug Crosshair Style", DebugCrosshair::CHOICES)
            .about("Which crosshair shows while the F3 screen is open.")
            .at("General", "HUD").keywords(&["f3", "debug crosshair"]).needs("enabled"),
        third_person_block_animation: ThirdPersonBlockAnimation = ThirdPersonBlockAnimation::V1_7 => Opt::dropdown("Third-Person Sword Blocking Pose", ThirdPersonBlockAnimation::CHOICES)
            .about("How the arm looks when blocking with a sword in third person.")
            .at("General", "Position").keywords(&["block hit", "blockhit", "sword block", "third person block"]).needs("enabled"),
        damage_tint_style: DamageTint = DamageTint::Vanilla => Opt::dropdown("Hit Color Style", DamageTint::CHOICES)
            .about("Which version's red hit color to use.")
            .at("General", "Interaction").keywords(&["red armor", "hurt color", "hit color", "red tint"]).needs("enabled"),
        hit_color_armor: HitColorArmor = HitColorArmor::Red => Opt::dropdown("Armor When Hit", HitColorArmor::CHOICES)
            .about("Whether armor turns red with the player when hit.")
            .at("General", "Interaction").keywords(&["red armor", "hurt color", "hit color"]).needs("enabled"),
        damage_tint_cape: bool = false => Opt::switch("Red Cape When Hit")
            .about("Turns capes red when the player is hit.")
            .at("General", "Interaction").needs("enabled"),
        lunar_block_hit_position: bool = false => Opt::switch("Old Lunar/CheatBreaker Block-Hit Position")
            .about("Uses the block hit position from old Lunar Client and CheatBreaker.")
            .at("Items", "Block Hitting and Swinging").keywords(&["block hit", "blockhit", "lunar", "cheatbreaker"]).needs("enabled"),
        always_usage_swing: bool = false => Opt::switch("Always Allow Block Hitting")
            .about("Block hitting swings even when you're not looking at a block or entity.")
            .at("Items", "Block Hitting and Swinging").keywords(&["block hit", "blockhit", "air swing"]).needs("enabled"),
        offhand_usage_swinging: bool = false => Opt::switch("Off-Hand Block Hitting")
            .about("Block hitting also swings your offhand.")
            .at("Items", "Block Hitting and Swinging").keywords(&["block hit", "blockhit", "offhand"]).needs("enabled"),
        fake_miss_penalty_swing: bool = true => Opt::switch("Swing on Missed Hits (1.7)")
            .about("Plays a swing during the short delay after a missed hit, so it looks like 1.7.")
            .at("Items", "Block Hitting and Swinging").needs("enabled"),
        fake_miss_penalty_particles: bool = false => Opt::switch("Show Particles on Missed Hits")
            .about("Shows the crit and sharpness particles a missed hit would have made.")
            .at("Items", "Block Hitting and Swinging").needs("enabled"),
        legacy_swing_animation: bool = false => Opt::switch("Remove Attack Cooldown Swing (1.8)")
            .about("Removes the 1.9+ attack cooldown animation from your swing.")
            .at("Items", "Block Hitting and Swinging").keywords(&["attack cooldown", "1.8 swing"]).needs("enabled"),
        reequip_speed: f32 = 0.4 => Opt::slider("Re-equip Animation Speed", 0.1, 1.0).step(0.05)
            .about("How fast the item switch animation plays.")
            .at("Items", "Block Hitting and Swinging").needs("enabled"),
        disable_swing_on_use: bool = false => Opt::switch("No Swing While Using Items (1.14)")
            .about("Stops the swing when you use an item. The fishing rod still swings.")
            .at("Items", "Block Hitting and Swinging").needs("enabled"),
        disable_swing_on_entity_interact: bool = false => Opt::switch("No Swing When Right-Clicking Entities (1.14)")
            .about("Stops the swing when you right-click entities like villagers.")
            .at("Items", "Block Hitting and Swinging").needs("enabled"),
        drop_swing: DropSwing = DropSwing::Vanilla => Opt::dropdown("Drop Item Swing", DropSwing::CHOICES)
            .about("1.8 doesn't swing your arm when you drop an item. 1.15 does.")
            .at("Items", "Block Hitting and Swinging").keywords(&["drop animation"]).needs("enabled"),
        swap_swing_animation: SwapSwingAnimation = SwapSwingAnimation::V26_2 => Opt::dropdown("Swing When Swapping Items", SwapSwingAnimation::CHOICES)
            .about("26.2: a swing switches to the new item's animation when you swap items. 26.3: a swing keeps the animation it started with.")
            .at("Items", "Block Hitting and Swinging").needs("enabled"),
        disable_hand_sway: bool = false => Opt::switch("Disable Hand Sway")
            .about("Stops your held item from swaying when you turn.")
            .at("Items", "Block Hitting and Swinging").needs("enabled"),
        strict_item_positions_in_third_person: bool = true => Opt::switch("Third-Person Positions for Known Items Only")
            .about("Only moves blocks, bows and tools in third person. Other items like food and pearls stay where they are.")
            .at("Items", "Held Item Positions").needs("enabled"),
        entity_item_positions: bool = true => Opt::switch("Item Positions on Mobs")
            .about("Mobs use the third-person item positions too.")
            .at("Items", "Held Item Positions").needs("enabled"),
        lunar_item_positions: bool = false => Opt::switch("Old Lunar/CheatBreaker Item Positions")
            .about("Uses the item positions from old Lunar Client and CheatBreaker.")
            .at("Items", "Held Item Positions").keywords(&["lunar", "cheatbreaker"]).needs("enabled"),
        thin_block_positions: bool = false => Opt::switch("Held Thin Block Position (1.7)")
            .about("Uses the old held position for thin blocks like carpets, slabs and pressure plates.")
            .at("Items", "Held Item Positions").needs("enabled"),
        skull_position: bool = false => Opt::switch("Held Skull Position (1.8)")
            .about("Uses the 1.8 held and inventory position for mob heads.")
            .at("Items", "Held Item Positions").needs("enabled"),
        held_item_visibility_in_boat: bool = false => Opt::switch("Show Held Item in Boats (1.8)")
            .about("Shows your held item while you row a boat.")
            .at("Items", "Held Item Positions").needs("enabled"),
        item_scale_x: f32 = 1.0 => Opt::slider("Item Scale X", 0.2, 2.0).step(0.1)
            .at("Items", "Custom Item Size and Position").keywords(&["item size", "small items", "smaller items", "viewmodel", "view model", "item position", "hand position"]).needs("enabled"),
        item_scale_y: f32 = 1.0 => Opt::slider("Item Scale Y", 0.2, 2.0).step(0.1)
            .at("Items", "Custom Item Size and Position").keywords(&["item size", "small items", "smaller items", "viewmodel", "view model", "item position", "hand position"]).needs("enabled"),
        item_scale_z: f32 = 1.0 => Opt::slider("Item Scale Z", 0.2, 2.0).step(0.1)
            .at("Items", "Custom Item Size and Position").keywords(&["item size", "small items", "smaller items", "viewmodel", "view model", "item position", "hand position"]).needs("enabled"),
        item_offset_x: f32 = 0.0 => Opt::number("Item Offset X", -360.0, 360.0)
            .at("Items", "Custom Item Size and Position").keywords(&["viewmodel", "view model", "item position", "hand position"]).needs("enabled"),
        item_offset_y: f32 = 0.0 => Opt::number("Item Offset Y", -360.0, 360.0)
            .at("Items", "Custom Item Size and Position").keywords(&["viewmodel", "view model", "item position", "hand position"]).needs("enabled"),
        item_offset_z: f32 = 0.0 => Opt::number("Item Offset Z", -360.0, 360.0)
            .at("Items", "Custom Item Size and Position").keywords(&["viewmodel", "view model", "item position", "hand position"]).needs("enabled"),
        item_rotation_x: f32 = 0.0 => Opt::number("Item Rotation X", -360.0, 360.0)
            .at("Items", "Custom Item Size and Position").keywords(&["viewmodel", "view model", "item position", "hand position"]).needs("enabled"),
        item_rotation_y: f32 = 0.0 => Opt::number("Item Rotation Y", -360.0, 360.0)
            .at("Items", "Custom Item Size and Position").keywords(&["viewmodel", "view model", "item position", "hand position"]).needs("enabled"),
        item_rotation_z: f32 = 0.0 => Opt::number("Item Rotation Z", -360.0, 360.0)
            .at("Items", "Custom Item Size and Position").keywords(&["viewmodel", "view model", "item position", "hand position"]).needs("enabled"),
        apply_customization_to_block_items: bool = true => Opt::switch("Apply to block items and skulls")
            .at("Items", "Custom Item Size and Position").needs("enabled"),
        scale_animations_with_item: bool = true => Opt::switch("Scale Animations With Item")
            .about("Swinging, blocking, eating and equipping follow your custom item size and position. Replaces Smart Item Swing Scaling, Scale Eating/Drinking With Item and Disable Swing Pivot.")
            .at("Items", "Custom Item Size and Position").needs("enabled"),
        scale_hand_with_item: bool = false => Opt::switch("Scale and Move Hand With Item")
            .about("Your empty hand uses the item size and position settings too.")
            .at("Items", "Custom Item Size and Position").keywords(&["viewmodel", "view model", "item position", "hand position"]).needs("enabled"),
        smart_swing_scaling: bool = false => Opt::switch("Smart Item Swing Scaling")
            .about("The swing follows your custom item size.")
            .at("Items", "Custom Item Size and Position").needs("enabled"),
        custom_swing_speed: bool = false => Opt::switch("Custom Swing Speed")
            .about("Turns on the swing speed settings below.")
            .at("Items", "Swing Speed").keywords(&["swing speed", "slow swing"]).needs("enabled"),
        item_swing_speed: f32 = 0.0 => Opt::slider("Item Swing Speed", -2.0, 1.0).step(0.1)
            .about("Changes how fast your hand swings.")
            .at("Items", "Swing Speed").needs("enabled"),
        haste_swing_speed: f32 = 0.0 => Opt::slider("Haste Swing Speed", -2.0, 1.0).step(0.1)
            .about("Changes how fast your hand swings while you have Haste.")
            .at("Items", "Swing Speed").needs("enabled"),
        mining_fatigue_swing_speed: f32 = 0.0 => Opt::slider("Mining Fatigue Swing Speed", -2.0, 1.0).step(0.1)
            .about("Changes how fast your hand swings while you have Mining Fatigue.")
            .at("Items", "Swing Speed").needs("enabled"),
        ignore_haste_speed: bool = false => Opt::switch("Ignore Haste Speed")
            .about("Haste doesn't speed up your swing.")
            .at("Items", "Swing Speed").needs("enabled"),
        ignore_mining_fatigue_speed: bool = false => Opt::switch("Ignore Mining Fatigue Speed")
            .about("Mining Fatigue doesn't slow down your swing.")
            .at("Items", "Swing Speed").needs("enabled"),
        disable_swing_translate: bool = false => Opt::switch("Disable Swing Translate")
            .about("Stops the item from moving while you swing.")
            .at("Items", "Swing Speed").needs("enabled"),
        disable_swing_pivot: bool = false => Opt::switch("Disable Swing Pivot")
            .about("Stops the item from pivoting while you swing.")
            .at("Items", "Swing Speed").needs("enabled"),
        disable_swing_rotation: bool = false => Opt::switch("Disable Swing Rotation")
            .about("Stops the item from rotating while you swing.")
            .at("Items", "Swing Speed").needs("enabled"),
        item_drops_face_camera_rotation_fix: bool = false => Opt::switch("Dropped Items Also Tilt Up and Down")
            .about("Dropped items that face the camera also tilt up and down toward it. Turn off to match 1.7.")
            .at("Items", "Dropped Items").needs("enabled"),
        glint_on_item_drops_2d: bool = true => Opt::switch("Glint on 2D Dropped Items (1.7)")
            .about("Shows the enchantment glint on 2D dropped items. Leave off to match 1.7.")
            .at("Items", "Dropped Items").needs("enabled"),
        item_framed_2d: bool = false => Opt::switch("2D Items in Item Frames (1.7)")
            .about("Shows items in item frames as flat sprites. Blocks stay 3D.")
            .at("Items", "Dropped Items").keywords(&["2d items", "flat items", "item frame"]).needs("enabled"),
        glint_on_item_framed_2d: bool = true => Opt::switch("Glint on 2D Framed Items (1.7)")
            .about("Shows the enchantment glint on 2D items in frames. Leave off to match 1.7.")
            .at("Items", "Dropped Items").needs("enabled"),
        item_pickup_position: bool = false => Opt::switch("Item Pickup Position (1.7)")
            .about("Picked-up items fly to your eyes instead of your body.")
            .at("Items", "Dropped Items").needs("enabled"),
        disable_item_pickup_animation: bool = false => Opt::switch("Disable Item Pickup Animation")
            .about("Removes the animation when you pick up items.")
            .at("Items", "Dropped Items").needs("enabled"),
        egg_snowball_particles: bool = false => Opt::switch("Snowball Particles for Eggs (1.7)")
            .about("Eggs break into snowball particles.")
            .at("Items", "Projectiles").needs("enabled"),
        xp_orb_position: bool = false => Opt::switch("XP Orb Position (1.7)")
            .about("Brings back the old XP orb position.")
            .at("Items", "Projectiles").needs("enabled"),
        durability_bar_colors: bool = false => Opt::switch("Old Durability Bar Colors (1.10)")
            .about("Brings back the old durability bar colors.")
            .at("Items", "Other").needs("enabled"),
        legacy_item_rarities: bool = false => Opt::switch("Old Item Rarity Colors (1.21.1)")
            .about("Brings back the old item rarity colors, including the old trident rarity.")
            .at("Items", "Other").needs("enabled"),
        colored_potion_bottles: bool = false => Opt::switch("Colored Potion Bottles")
            .about("Colors the whole potion bottle, not just the liquid.")
            .at("Items", "Potions").needs("enabled"),
        thin_fishing_rod_line_thickness: bool = false => Opt::switch("Super Thin Fishing Line (1.14?)")
            .about("Makes the fishing line very thin. Overrides the setting above.")
            .at("Items", "Fishing Rod Line").needs("enabled"),
        custom_rod_line: bool = false => Opt::switch("Custom Fishing Line Position")
            .about("Moves the first-person fishing line by the amounts below.")
            .at("Items", "Fishing Rod Line").needs("enabled"),
        rod_line_position_x: f32 = 0.0 => Opt::slider("Fishing Line X Offset", -2.0, 2.0).step(0.01)
            .about("Moves the first-person fishing line left or right.")
            .at("Items", "Fishing Rod Line").needs("enabled"),
        rod_line_position_y: f32 = 0.0 => Opt::slider("Fishing Line Y Offset", -2.0, 2.0).step(0.01)
            .about("Moves the first-person fishing line up or down.")
            .at("Items", "Fishing Rod Line").needs("enabled"),
        rod_line_position_z: f32 = 0.0 => Opt::slider("Fishing Line Z Offset", -2.0, 2.0).step(0.01)
            .about("Moves the first-person fishing line forward or back.")
            .at("Items", "Fishing Rod Line").needs("enabled"),
        swing_position_x: f32 = 0.0 => Opt::slider("Swing Position X", -2.0, 2.0).step(0.01)
            .about("Moves the item swing left or right.")
            .at("Items", "Swing Position").needs("enabled"),
        swing_position_y: f32 = 0.0 => Opt::slider("Swing Position Y", -2.0, 2.0).step(0.01)
            .about("Moves the item swing up or down.")
            .at("Items", "Swing Position").needs("enabled"),
        swing_position_z: f32 = 0.0 => Opt::slider("Swing Position Z", -2.0, 2.0).step(0.01)
            .about("Moves the item swing forward or back.")
            .at("Items", "Swing Position").needs("enabled"),
        consume_position_x: f32 = 0.0 => Opt::slider("Eating/Drinking Position X", -2.0, 2.0).step(0.01)
            .about("Moves the item while eating or drinking left or right.")
            .at("Items", "Eating and Drinking Position").needs("enabled"),
        consume_position_y: f32 = 0.0 => Opt::slider("Eating/Drinking Position Y", -2.0, 2.0).step(0.01)
            .about("Moves the item while eating or drinking up or down.")
            .at("Items", "Eating and Drinking Position").needs("enabled"),
        consume_position_z: f32 = 0.0 => Opt::slider("Eating/Drinking Position Z", -2.0, 2.0).step(0.01)
            .about("Moves the item while eating or drinking forward or back.")
            .at("Items", "Eating and Drinking Position").needs("enabled"),
        consume_rotation_x: f32 = 0.0 => Opt::slider("Eating/Drinking Rotation X", -180.0, 180.0).step(1.0)
            .about("Rotates the item while eating or drinking around the X axis, in degrees.")
            .at("Items", "Eating and Drinking Position").needs("enabled"),
        consume_rotation_y: f32 = 0.0 => Opt::slider("Eating/Drinking Rotation Y", -180.0, 180.0).step(1.0)
            .about("Rotates the item while eating or drinking around the Y axis, in degrees.")
            .at("Items", "Eating and Drinking Position").needs("enabled"),
        consume_rotation_z: f32 = 0.0 => Opt::slider("Eating/Drinking Rotation Z", -180.0, 180.0).step(1.0)
            .about("Rotates the item while eating or drinking around the Z axis, in degrees.")
            .at("Items", "Eating and Drinking Position").needs("enabled"),
        consume_scale: f32 = 0.0 => Opt::slider("Eating/Drinking Scale", -1.0, 1.0).step(0.01)
            .about("Makes the item bigger or smaller while eating or drinking.")
            .at("Items", "Eating and Drinking Position").needs("enabled"),
        consume_intensity: f32 = 0.0 => Opt::slider("Eating/Drinking Intensity", -1.0, 1.0).step(0.05)
            .about("How much the item bobs while eating or drinking.")
            .at("Items", "Eating and Drinking Position").needs("enabled"),
        consume_speed: f32 = 0.0 => Opt::slider("Eating/Drinking Speed", -1.0, 1.0).step(0.05)
            .about("How fast the item bobs while eating or drinking.")
            .at("Items", "Eating and Drinking Position").needs("enabled"),
        scale_consume_with_item: bool = false => Opt::switch("Scale Eating/Drinking With Item")
            .about("Eating and drinking follow your custom item size.")
            .at("Items", "Eating and Drinking Position").needs("enabled"),
        disable_consume_centering: bool = false => Opt::switch("Disable Eating/Drinking Centering")
            .about("Keeps the item on its side of the screen while eating or drinking.")
            .at("Items", "Eating and Drinking Position").needs("enabled"),
        blocking_position_x: f32 = 0.0 => Opt::slider("Sword Block Position X", -2.0, 2.0).step(0.01)
            .about("Moves the sword while blocking left or right.")
            .at("Items", "Sword Block Position").needs("enabled"),
        blocking_position_y: f32 = 0.0 => Opt::slider("Sword Block Position Y", -2.0, 2.0).step(0.01)
            .about("Moves the sword while blocking up or down.")
            .at("Items", "Sword Block Position").needs("enabled"),
        blocking_position_z: f32 = 0.0 => Opt::slider("Sword Block Position Z", -2.0, 2.0).step(0.01)
            .about("Moves the sword while blocking forward or back.")
            .at("Items", "Sword Block Position").needs("enabled"),
        blocking_rotation_x: f32 = 0.0 => Opt::slider("Sword Block Rotation X", -180.0, 180.0).step(1.0)
            .about("Rotates the sword while blocking around the X axis, in degrees.")
            .at("Items", "Sword Block Position").needs("enabled"),
        blocking_rotation_y: f32 = 0.0 => Opt::slider("Sword Block Rotation Y", -180.0, 180.0).step(1.0)
            .about("Rotates the sword while blocking around the Y axis, in degrees.")
            .at("Items", "Sword Block Position").needs("enabled"),
        blocking_rotation_z: f32 = 0.0 => Opt::slider("Sword Block Rotation Z", -180.0, 180.0).step(1.0)
            .about("Rotates the sword while blocking around the Z axis, in degrees.")
            .at("Items", "Sword Block Position").needs("enabled"),
        blocking_scale: f32 = 0.0 => Opt::slider("Sword Block Scale", -1.0, 1.0).step(0.01)
            .about("Makes the sword bigger or smaller while blocking.")
            .at("Items", "Sword Block Position").needs("enabled"),
        dropped_position_x: f32 = 0.0 => Opt::slider("Dropped Item Position X", -2.0, 2.0).step(0.01)
            .about("Moves dropped items left or right.")
            .at("Items", "Dropped Item Position").needs("enabled"),
        dropped_position_y: f32 = 0.0 => Opt::slider("Dropped Item Position Y", -2.0, 2.0).step(0.01)
            .about("Moves dropped items up or down.")
            .at("Items", "Dropped Item Position").needs("enabled"),
        dropped_position_z: f32 = 0.0 => Opt::slider("Dropped Item Position Z", -2.0, 2.0).step(0.01)
            .about("Moves dropped items forward or back.")
            .at("Items", "Dropped Item Position").needs("enabled"),
        dropped_rotation_x: f32 = 0.0 => Opt::slider("Dropped Item Rotation X", -180.0, 180.0).step(1.0)
            .about("Rotates dropped items around the X axis, in degrees.")
            .at("Items", "Dropped Item Position").needs("enabled"),
        dropped_rotation_y: f32 = 0.0 => Opt::slider("Dropped Item Rotation Y", -180.0, 180.0).step(1.0)
            .about("Rotates dropped items around the Y axis, in degrees.")
            .at("Items", "Dropped Item Position").needs("enabled"),
        dropped_rotation_z: f32 = 0.0 => Opt::slider("Dropped Item Rotation Z", -180.0, 180.0).step(1.0)
            .about("Rotates dropped items around the Z axis, in degrees.")
            .at("Items", "Dropped Item Position").needs("enabled"),
        dropped_scale: f32 = 0.0 => Opt::slider("Dropped Item Scale", -1.0, 1.0).step(0.01)
            .about("Makes dropped items bigger or smaller.")
            .at("Items", "Dropped Item Position").needs("enabled"),
        projectile_position_x: f32 = 0.0 => Opt::slider("Thrown Projectile Position X", -2.0, 2.0).step(0.01)
            .about("Moves thrown projectiles left or right.")
            .at("Items", "Thrown Projectile Position").needs("enabled"),
        projectile_position_y: f32 = 0.0 => Opt::slider("Thrown Projectile Position Y", -2.0, 2.0).step(0.01)
            .about("Moves thrown projectiles up or down.")
            .at("Items", "Thrown Projectile Position").needs("enabled"),
        projectile_position_z: f32 = 0.0 => Opt::slider("Thrown Projectile Position Z", -2.0, 2.0).step(0.01)
            .about("Moves thrown projectiles forward or back.")
            .at("Items", "Thrown Projectile Position").needs("enabled"),
        projectile_rotation_x: f32 = 0.0 => Opt::slider("Thrown Projectile Rotation X", -180.0, 180.0).step(1.0)
            .about("Rotates thrown projectiles around the X axis, in degrees.")
            .at("Items", "Thrown Projectile Position").needs("enabled"),
        projectile_rotation_y: f32 = 0.0 => Opt::slider("Thrown Projectile Rotation Y", -180.0, 180.0).step(1.0)
            .about("Rotates thrown projectiles around the Y axis, in degrees.")
            .at("Items", "Thrown Projectile Position").needs("enabled"),
        projectile_rotation_z: f32 = 0.0 => Opt::slider("Thrown Projectile Rotation Z", -180.0, 180.0).step(1.0)
            .about("Rotates thrown projectiles around the Z axis, in degrees.")
            .at("Items", "Thrown Projectile Position").needs("enabled"),
        projectile_scale: f32 = 0.0 => Opt::slider("Thrown Projectile Scale", -1.0, 1.0).step(0.01)
            .about("Makes thrown projectiles bigger or smaller.")
            .at("Items", "Thrown Projectile Position").needs("enabled"),
        fireball_position_x: f32 = 0.0 => Opt::slider("Fireball Position X", -2.0, 2.0).step(0.01)
            .about("Moves fireballs left or right.")
            .at("Items", "Fireball Position").needs("enabled"),
        fireball_position_y: f32 = 0.0 => Opt::slider("Fireball Position Y", -2.0, 2.0).step(0.01)
            .about("Moves fireballs up or down.")
            .at("Items", "Fireball Position").needs("enabled"),
        fireball_position_z: f32 = 0.0 => Opt::slider("Fireball Position Z", -2.0, 2.0).step(0.01)
            .about("Moves fireballs forward or back.")
            .at("Items", "Fireball Position").needs("enabled"),
        fireball_rotation_x: f32 = 0.0 => Opt::slider("Fireball Rotation X", -180.0, 180.0).step(1.0)
            .about("Rotates fireballs around the X axis, in degrees.")
            .at("Items", "Fireball Position").needs("enabled"),
        fireball_rotation_y: f32 = 0.0 => Opt::slider("Fireball Rotation Y", -180.0, 180.0).step(1.0)
            .about("Rotates fireballs around the Y axis, in degrees.")
            .at("Items", "Fireball Position").needs("enabled"),
        fireball_rotation_z: f32 = 0.0 => Opt::slider("Fireball Rotation Z", -180.0, 180.0).step(1.0)
            .about("Rotates fireballs around the Z axis, in degrees.")
            .at("Items", "Fireball Position").needs("enabled"),
        fireball_scale: f32 = 0.0 => Opt::slider("Fireball Scale", -1.0, 1.0).step(0.01)
            .about("Makes fireballs bigger or smaller.")
            .at("Items", "Fireball Position").needs("enabled"),
        sneak_eye_height: SneakEyeHeight = SneakEyeHeight::Vanilla => Opt::dropdown("Sneak Eye Height", SneakEyeHeight::CHOICES)
            .about("How far the camera drops when you sneak. 1.8 drops it a little, 1.14 drops it to the 1.14+ height. Only changes the view, not your real eye position.")
            .at("Players", "Player Animations").needs("enabled"),
        sneak_bobbing: SneakBobbing = SneakBobbing::Vanilla => Opt::dropdown("View Bobbing While Sneaking", SneakBobbing::CHOICES)
            .about("1.21.1 stops view bobbing while sneaking. 1.21.2 keeps it going at sneaking speed.")
            .at("Players", "Player Animations").needs("enabled"),
        backwards_walking: BackwardsWalking = BackwardsWalking::Vanilla => Opt::dropdown("Backwards Walking", BackwardsWalking::CHOICES)
            .about("1.8 turns the body sideways when walking backwards. 1.12 keeps it facing forward.")
            .at("Players", "Player Animations").needs("enabled"),
        head_rotation_interpolation: HeadRotationInterpolation = HeadRotationInterpolation::Vanilla => Opt::dropdown("Head Rotation Interpolation", HeadRotationInterpolation::CHOICES)
            .about("1.8 snaps other players' and mobs' heads to each server update. 1.13 smooths the movement.")
            .at("Players", "Player Animations").needs("enabled"),
        uncap_blocking_head_rotation: bool = false => Opt::switch("Free Head Rotation While Blocking (1.20.1)")
            .about("Undoes the 1.20.2 limit on head rotation while blocking.")
            .at("Players", "Player Animations").needs("enabled"),
        bow_arm_movement: bool = false => Opt::switch("Third-Person Bow Arm Movement (1.7)")
            .about("Uses the old third-person body movement when drawing a bow.")
            .at("Players", "Player Animations").needs("enabled"),
        slim_arm_position: SlimArmPosition = SlimArmPosition::Vanilla => Opt::dropdown("Slim Arm Position", SlimArmPosition::CHOICES)
            .about("1.8 places slim (Alex) arms half a pixel lower than wide arms. 1.15 puts them at the same height.")
            .at("Players", "Player Animations").needs("enabled"),
        death_limbs: bool = false => Opt::switch("Keep Limbs Moving on Death")
            .about("Entities keep animating their limbs after they die.")
            .at("Players", "Player Animations").needs("enabled"),
        offset_hurt_tilt_time: bool = false => Opt::switch("Offset Hurt Tilt Time (1.7)")
            .about("Holds the damage tilt until the next tick, then starts it one tick in, like 1.7.")
            .at("Players", "Hurt Camera").needs("enabled"),
        cape_movement: CapeMovement = CapeMovement::V1_13 => Opt::dropdown("Cape Movement", CapeMovement::CHOICES)
            .about("Which version's cape movement to use. In 1.12 and below the cape can spin around and lean sideways without a limit.")
            .at("Players", "Cape").needs("enabled"),
        disable_cape_lean: bool = false => Opt::switch("Disable Cape Lean (OF)")
            .about("Removes the cape's lean, matching OptiFine capes.")
            .at("Players", "Cape").needs("enabled"),
        disable_cape_swing_rotation: bool = false => Opt::switch("Don't Swing Cape When Attacking (1.20)")
            .about("Stops the cape from turning with your body when you swing your arm.")
            .at("Players", "Cape").needs("enabled"),
        cape_chestplate_translation: bool = false => Opt::switch("Don't Move Cape With a Chestplate (1.7)")
            .about("Stops a chestplate from pushing the cape a few pixels outward.")
            .at("Players", "Cape").needs("enabled"),
        cape_sneak_position: bool = false => Opt::switch("Cape Sneaking Position (1.7)")
            .about("Uses the old cape position while sneaking.")
            .at("Players", "Cape").needs("enabled"),
        dinnerbone_mode: bool = false => Opt::switch("Dinnerbone Mode (Players)")
            .about("Turns players upside down, like Dinnerbone.")
            .at("Players", "Fun").needs("enabled"),
        dinnerbone_mode_entities: bool = false => Opt::switch("Dinnerbone Mode (All Entities)")
            .about("Turns every entity upside down, like Dinnerbone.")
            .at("Players", "Fun").needs("enabled"),
        wavy_arms: bool = false => Opt::switch("Wavy Arms (Indev)")
            .about("Brings back the wavy arms from Indev.")
            .at("Players", "Fun").needs("enabled"),
        center_scrollable_list_widgets: bool = false => Opt::switch("Center Menu Lists (1.7)")
            .about("Centers scrollable lists in menus.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        list_widget_selected_border_color: bool = false => Opt::switch("Old Selected List Border Color (1.15)")
            .about("Uses the old border color for the selected entry in lists.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        legacy_widget_hover_text_color: bool = false => Opt::switch("Old Widget Hover Text Colors (1.14)")
            .about("Brings back the yellow hover text and gray text colors on buttons.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        disable_debug_hud_background: bool = false => Opt::switch("No F3 Text Background (1.7)")
            .about("Removes the background behind the F3 debug text.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        debug_hud_text_shadow: bool = false => Opt::switch("F3 Text Shadow (1.7)")
            .about("Adds a shadow to the F3 debug text.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        disable_camera_transparent_passthrough: bool = false => Opt::switch("Third-Person Camera Stops at Glass (1.15)")
            .about("Stops the third-person camera from passing through glass and similar blocks.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        tooltip_style_rendering: bool = false => Opt::switch("Old Tooltip Style (1.20)")
            .about("Brings back the tooltip corners removed in 1.21.2. Turn this off if your resource pack has its own tooltip texture.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        slot_hover_style_rendering: bool = false => Opt::switch("Old Inventory Slot Highlight (1.20)")
            .about("Brings back the pre-1.21.2 slot highlight. Turn this off if your resource pack has its own slot highlight texture.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        list_background_gradient: bool = false => Opt::switch("Old List Background Gradient (1.20.4)")
            .about("Brings back the gradient behind lists in menus.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        panorama_rendering: bool = false => Opt::switch("Old Title Screen Panorama (1.12.2)")
            .about("Draws the title screen panorama the old way. This replaces the panorama overlay from resource packs.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        legacy_loading_screen: bool = false => Opt::switch("Old Loading Screen (1.13)")
            .about("Brings back the old loading and resource reload screen.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        legacy_loading_screen_progress_bar: bool = false => Opt::switch("Old Loading Screen Progress Bar")
            .about("Shows a progress bar on the legacy loading screen.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        old_chat_position: bool = false => Opt::switch("Old Chat Position (1.11)")
            .about("Moves chat back to its old position.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        old_crosshair_position: bool = false => Opt::switch("Old Crosshair Position (1.13)")
            .about("Moves the crosshair 1 pixel to its old position.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        disconnect_server_to_title_screen: bool = false => Opt::switch("Disconnect To Title Screen (1.7)")
            .about("Sends you to the title screen instead of the server list when you leave a server.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        old_crafting_slots_position: bool = false => Opt::switch("Old Crafting Slots Position (1.8)")
            .about("Moves the inventory crafting grid down and left, and moves the offhand slot to make room.")
            .at("Screen", "Menus and HUD").needs("enabled"),
        glint_affects_armor_tint: bool = false => Opt::switch("Red Tint on Armor Glint (1.14.4)")
            .about("The red hit tint also colors the armor glint. Needs Armor When Hit set to Turns Red. Doesn't work with Improved Transparency.")
            .at("World", "Hit Color (Damage Tint)").needs("enabled"),
        damage_tint_held_items: DamageTintHeldItems = DamageTintHeldItems::Off => Opt::dropdown("Red Held Item When Hit", DamageTintHeldItems::CHOICES)
            .about("Turns your held item red when you're hit, in the views you pick.")
            .at("World", "Hit Color (Damage Tint)").needs("enabled"),
        lock_blocking_arm_rotation: bool = false => Opt::switch("Lock Third-Person Blocking Arm (1.19.4)")
            .about("Locks the arm in place while blocking in third person.")
            .at("World", "World and Rendering").needs("enabled"),
        block_mining_progress: BlockMiningProgress = BlockMiningProgress::Vanilla => Opt::dropdown("Block Breaking Cracks", BlockMiningProgress::CHOICES)
            .about("1.8 shows block cracks only after the first stage. 1.20 shows them as soon as you start mining.")
            .at("World", "World and Rendering").needs("enabled"),
        persistent_block_outline: bool = false => Opt::switch("Always Show Block Outline (1.7)")
            .about("Shows the block outline in every game mode.")
            .at("World", "World and Rendering").needs("enabled"),
        block_outline_rendering: bool = false => Opt::switch("Old Block Outline (1.14)")
            .about("Brings back the old block outline.")
            .at("World", "World and Rendering").needs("enabled"),
        restore_particle_blending: bool = false => Opt::switch("Blend Potion Particle Colors (1.20.6)")
            .about("Blends potion effect particle colors together again.")
            .at("World", "World and Rendering").needs("enabled"),
        projectile_age_check: bool = false => Opt::switch("Show Projectiles Right Away (1.14)")
            .about("Shows projectiles from the moment they're thrown.")
            .at("World", "World and Rendering").needs("enabled"),
        disable_model_whilst_sleeping: bool = false => Opt::switch("Hide Own Player While Sleeping (1.12)")
            .about("Hides your own player model while you sleep.")
            .at("World", "World and Rendering").needs("enabled"),
        flame_dimensions: bool = false => Opt::switch("Old Third-Person Fire Size (1.12.2)")
            .about("Burning entities use a fixed flame size in third person.")
            .at("World", "World and Rendering").needs("enabled"),
        held_item_arm_logic: bool = false => Opt::switch("Held Item Arm Position (1.8)")
            .about("Tilts your first-person arm when holding an item, like 1.8. Easiest to see when switching from an empty slot.")
            .at("World", "World and Rendering").needs("enabled"),
        disable_inventory_entity_scissor: bool = false => Opt::switch("Show Full Player Model in Inventory")
            .about("Lets the player model in the inventory draw outside its box.")
            .at("World", "World and Rendering").needs("enabled"),
        max_glint_properties: bool = false => Opt::switch("Max Glint Speed and Strength")
            .about("Glint uses full speed and strength by default.")
            .at("World", "World and Rendering").needs("enabled"),
        flame_offset: bool = false => Opt::switch("Third-Person Fire Offset (1.7)")
            .about("Brings back the old third-person flame offset.")
            .at("World", "World and Rendering").needs("enabled"),
        fast_grass: bool = false => Opt::switch("Fast Grass (1.7-fast)")
            .about("Grass block sides aren't tinted by the biome.")
            .at("World", "World and Rendering").needs("enabled"),
        old_y0_height: bool = false => Opt::switch("Old Y0 Height (1.16)")
            .about("Treats Y 0 as the bottom of the world again.")
            .at("World", "World and Rendering").needs("enabled"),
        old_water_overlay_opacity: bool = false => Opt::switch("Old Water Overlay Opacity (1.12.2)")
            .about("Uses the old half-transparent overlay when you're underwater.")
            .at("World", "World and Rendering").needs("enabled"),
        old_water_color_fog: bool = false => Opt::switch("Old Water Color Fog (1.12.2)")
            .about("Uses the old underwater fog color.")
            .at("World", "World and Rendering").needs("enabled"),
        old_water_color_effects: bool = false => Opt::switch("Old Water Color Effects (1.12.2)")
            .about("Uses the old water color in every biome. Needs a resource pack.")
            .at("World", "World and Rendering").needs("enabled"),
        disable_random_block_rotations: bool = false => Opt::switch("No Random Block Rotations (1.7)")
            .about("Stops blocks like grass and stone from being randomly rotated.")
            .at("World", "World and Rendering").needs("enabled"),
        legacy_diffuse_lighting: bool = false => Opt::switch("Old Item and Entity Shading (1.15.2)")
            .about("Uses the old shading on models.")
            .at("World", "World and Rendering").needs("enabled"),
        legacy_lightmap: bool = false => Opt::switch("Old Lightmap (1.12.2)")
            .at("World", "World and Rendering").needs("enabled"),
        legacy_fog_darkness: bool = false => Opt::switch("Old Fog Darkness (1.13.1)")
            .at("World", "World and Rendering").needs("enabled"),
        legacy_splash_position: bool = false => Opt::switch("Old Title Screen Splash Position (1.12.2)")
            .at("World", "World and Rendering").needs("enabled"),
        old_cloud_rendering: bool = false => Opt::switch("Old Cloud Rendering (1.21.5)")
            .about("Brings back the cloud rendering from before 1.21.6.")
            .at("World", "Sky").needs("enabled"),
        cloud_height: bool = false => Opt::switch("Old Cloud Height (1.16)")
            .about("Moves clouds back to height 128.")
            .at("World", "Sky").needs("enabled"),
        blue_void_sky: bool = false => Opt::switch("Blue Lower Sky (1.13)")
            .about("Brings back the blue lower half of the sky (MC-257056).")
            .at("World", "Sky").needs("enabled"),
        player_void_box: bool = false => Opt::switch("Player Void Box (1.12.2)")
            .about("Brings back the dark box around you when you fall into the void.")
            .at("World", "Sky").needs("enabled"),
        void_fog: VoidFog = VoidFog::Off => Opt::dropdown("Void Fog and Particles (1.7)", VoidFog::CHOICES)
            .about("Brings back void fog and void particles.")
            .at("World", "Sky").needs("enabled"),
        planar_sky_fog: bool = false => Opt::switch("Planar Sky Fog")
            .about("Uses flat sky fog, also known as OptiFine Fast Fog.")
            .at("World", "Sky").needs("enabled"),
        fix_sneaking_feet_position: bool = true => Opt::switch("Fix Sneaking Feet Position (1.11)")
            .about("Fixes the player model's feet position while sneaking.")
            .at("Fixes", "Fixes").needs("enabled"),
        fix_mirror_arm_swing: bool = true => Opt::switch("Fix Arm Swing Mirroring")
            .about("Fixes the left arm swing being mirrored.")
            .at("Fixes", "Fixes").needs("enabled"),
        fix_off_hand_using_pose: bool = true => Opt::switch("Fix Offhand Pose Whilst Using An Item (1.17)")
            .about("Stops your offhand from dropping its pose when you use an item in your main hand.")
            .at("Fixes", "Fixes").needs("enabled"),
        fix_cast_line_check: bool = true => Opt::switch("Fix Arm-Related Fishing Rod Cast Line Check (MC-109263)")
            .about("Fixes which arm the fishing line comes from.")
            .at("Fixes", "Fixes").needs("enabled"),
        fix_cast_line_swing: bool = true => Opt::switch("Fix Left-Handed Fishing Rod Swing")
            .about("Fixes the swing when you cast a fishing rod.")
            .at("Fixes", "Fixes").needs("enabled"),
        fix_fireball_clientside_visual: bool = true => Opt::switch("Fix Fireball Clientside Fire (1.13)")
            .about("Stops fire charges from showing fake fire. Client side only, safe on servers.")
            .at("Fixes", "Fixes").needs("enabled"),
        fix_text_strikethrough_style: bool = true => Opt::switch("Fix Text Strikethrough Style (1.12.2)")
            .about("Moves the strikethrough line on text back to its old position.")
            .at("Fixes", "Fixes").needs("enabled"),
        fix_high_attack_speed_indicator: bool = true => Opt::switch("Fix High Attack Speed Crosshair Indicator")
            .about("Hides the attack indicator when your attack speed is very high (MC-268420).")
            .at("Fixes", "Fixes").needs("enabled"),
        view_bobbing_tilt: ViewBobbingTilt = ViewBobbingTilt::Vanilla => Opt::dropdown("View Bobbing Tilt", ViewBobbingTilt::CHOICES)
            .about("1.8 tilts the camera while falling or flying up. 1.14 doesn't (MC-225335).")
            .at("Fixes", "Fixes").needs("enabled"),
        up_min_pixel_transparency_limit: bool = true => Opt::switch("Fix Nearly Invisible Texture Pixels")
            .about("Fixes textures with invisible pixels that show up wrong.")
            .at("Fixes", "Fixes").needs("enabled"),
        use_equip_animation: UseEquipAnimation = UseEquipAnimation::V1_8 => Opt::dropdown("Equip Animation When Using Items", UseEquipAnimation::CHOICES)
            .about("1.8 doesn't play the equip animation when you use an item. 1.9 does.")
            .at("Fixes", "Fixes").needs("enabled"),
        fix_item_usage_visual_in_gui: bool = true => Opt::switch("Keep Item Use Animation in GUIs")
            .about("Keeps item use animations like blocking playing while a menu is open.")
            .at("Fixes", "Fixes").needs("enabled"),
        fix_double_usage_visual: bool = true => Opt::switch("Fix Double Item Usage Visual")
            .about("Fixes items appearing to be used twice on high ping.")
            .at("Fixes", "Fixes").needs("enabled"),
        fix_armor_swap_empty_hand: bool = true => Opt::switch("Fix Empty Hand When Equipping Armor")
            .about("Keeps the armor or elytra in hand while it lowers instead of flashing an empty hand when you equip it.")
            .at("Fixes", "Fixes").needs("enabled"),
        old_sky_rendering_check: bool = true => Opt::switch("Hide Sky at Low Render Distance")
            .about("Hides the sky at a render distance of 4 or less.")
            .at("Fixes", "Fixes").needs("enabled"),
        smooth_particles: bool = true => Opt::switch("Smooth Particles (1.13)")
            .about("Animated particles change texture smoothly.")
            .at("Fixes", "Fixes").needs("enabled"),
    }
}

pub(super) fn to_1_7(s: &mut OldAnimations) {
    s.sneak_animation = SneakAnimation::V1_7;
    s.longer_unsneak = Unsneak::Long;
    s.cape_movement = CapeMovement::V1_12;
    s.disable_cape_lean = false;
    s.disable_cape_swing_rotation = true;
    s.cape_chestplate_translation = true;
    s.cape_sneak_position = true;
    s.backwards_walking = BackwardsWalking::V1_8;
    s.uncap_blocking_head_rotation = true;
    s.head_rotation_interpolation = HeadRotationInterpolation::V1_8;
    s.sneak_bobbing = SneakBobbing::V1_21_1;
    s.death_limbs = true;
    s.bow_arm_movement = true;
    s.slim_arm_position = SlimArmPosition::V1_8;
    s.damage_tilt = DamageTilt::V1_8;
    s.offset_hurt_tilt_time = true;
    s.third_person_crosshair = ThirdPersonCrosshair::V1_8;
    s.health_bar_flashing = HeartFlashing::V1_7;
    s.center_scrollable_list_widgets = true;
    s.list_widget_selected_border_color = true;
    s.legacy_widget_hover_text_color = true;
    s.disable_debug_hud_background = true;
    s.debug_hud_text_shadow = true;
    s.disable_camera_transparent_passthrough = true;
    s.tooltip_style_rendering = true;
    s.slot_hover_style_rendering = true;
    s.list_background_gradient = true;
    s.inventory_effects = InventoryEffects::V1_8;
    s.panorama_rendering = true;
    s.legacy_loading_screen = true;
    s.old_chat_position = true;
    s.old_crosshair_position = true;
    s.disconnect_server_to_title_screen = true;
    s.camera_version = CameraVersion::V1_8;
    s.thin_fishing_rod_line_thickness = false;
    s.item_glint = ItemGlint::V1_7;
    s.armor_glint = ArmorGlint::V1_8;
    s.potion_glint = PotionGlint::V1_7;
    s.glint_on_item_drops_2d = false;
    s.glint_on_item_framed_2d = false;
    s.item_drops_face_camera_rotation_fix = false;
    s.dropped_items_2d = DroppedItems::Flat;
    s.item_framed_2d = true;
    s.first_person_item_positions = FirstPersonItemPositions::V1_7;
    s.third_person_item_positions = ThirdPersonItemPositions::V1_7;
    s.thin_block_positions = true;
    s.skull_position = true;
    s.fishing_rod_version = FishingRodVersion::V1_7;
    s.punching_during_usage = BlockHitting::V1_7;
    s.equip_animation_version = EquipAnimationVersion::V1_7;
    s.disable_swing_on_use = true;
    s.drop_swing = DropSwing::V1_8;
    s.disable_swing_on_entity_interact = true;
    s.using_texture_in_gui = UsingTextureInGUI::V1_8;
    s.durability_bar_colors = true;
    s.legacy_item_rarities = true;
    s.held_item_visibility_in_boat = true;
    s.item_pickup_position = true;
    s.egg_snowball_particles = true;
    s.blue_void_sky = true;
    s.planar_sky_fog = true;
    s.cloud_height = true;
    s.player_void_box = true;
    s.third_person_block_animation = ThirdPersonBlockAnimation::V1_7;
    s.lock_blocking_arm_rotation = true;
    s.projectile_age_check = true;
    s.block_mining_progress = BlockMiningProgress::V1_8;
    s.disable_inventory_entity_scissor = true;
    s.block_outline_rendering = true;
    s.disable_model_whilst_sleeping = true;
    s.hit_color_armor = HitColorArmor::Red;
    s.glint_affects_armor_tint = false;
    s.damage_tint_style = DamageTint::V1_7;
    s.max_glint_properties = true;
    s.restore_particle_blending = true;
    s.held_item_arm_logic = false;
    s.flame_dimensions = true;
    s.flame_offset = true;
    s.persistent_block_outline = true;
    s.old_cloud_rendering = true;
    s.fast_grass = false;
    s.void_fog = VoidFog::Particles;
    s.old_water_overlay_opacity = true;
    s.old_water_color_fog = true;
    s.disable_random_block_rotations = true;
    s.legacy_diffuse_lighting = true;
    s.legacy_lightmap = true;
    s.legacy_fog_darkness = true;
    s.legacy_splash_position = true;
}

pub(super) fn to_1_8(s: &mut OldAnimations) {
    s.sneak_animation = SneakAnimation::V1_8;
    s.longer_unsneak = Unsneak::MatchSneakAnimation;
    s.cape_movement = CapeMovement::V1_12;
    s.disable_cape_lean = false;
    s.disable_cape_swing_rotation = true;
    s.cape_chestplate_translation = false;
    s.cape_sneak_position = false;
    s.backwards_walking = BackwardsWalking::V1_8;
    s.uncap_blocking_head_rotation = true;
    s.head_rotation_interpolation = HeadRotationInterpolation::V1_8;
    s.sneak_bobbing = SneakBobbing::V1_21_1;
    s.death_limbs = true;
    s.bow_arm_movement = false;
    s.slim_arm_position = SlimArmPosition::V1_8;
    s.damage_tilt = DamageTilt::V1_8;
    s.offset_hurt_tilt_time = false;
    s.third_person_crosshair = ThirdPersonCrosshair::V1_8;
    s.health_bar_flashing = HeartFlashing::V1_8;
    s.center_scrollable_list_widgets = false;
    s.list_widget_selected_border_color = true;
    s.legacy_widget_hover_text_color = true;
    s.disable_debug_hud_background = false;
    s.debug_hud_text_shadow = false;
    s.disable_camera_transparent_passthrough = true;
    s.tooltip_style_rendering = true;
    s.slot_hover_style_rendering = true;
    s.list_background_gradient = true;
    s.inventory_effects = InventoryEffects::V1_8;
    s.panorama_rendering = true;
    s.legacy_loading_screen = true;
    s.old_chat_position = true;
    s.old_crosshair_position = true;
    s.disconnect_server_to_title_screen = false;
    s.camera_version = CameraVersion::V1_8;
    s.thin_fishing_rod_line_thickness = false;
    s.item_glint = ItemGlint::V1_8;
    s.armor_glint = ArmorGlint::V1_8;
    s.potion_glint = PotionGlint::V1_8;
    s.glint_on_item_drops_2d = true;
    s.glint_on_item_framed_2d = true;
    s.item_drops_face_camera_rotation_fix = false;
    s.dropped_items_2d = DroppedItems::Model;
    s.item_framed_2d = false;
    s.first_person_item_positions = FirstPersonItemPositions::V1_8;
    s.third_person_item_positions = ThirdPersonItemPositions::V1_8;
    s.thin_block_positions = false;
    s.skull_position = true;
    s.fishing_rod_version = FishingRodVersion::V1_8;
    s.punching_during_usage = BlockHitting::V1_8;
    s.equip_animation_version = EquipAnimationVersion::V1_8;
    s.disable_swing_on_use = true;
    s.drop_swing = DropSwing::V1_8;
    s.disable_swing_on_entity_interact = true;
    s.using_texture_in_gui = UsingTextureInGUI::V1_8;
    s.durability_bar_colors = true;
    s.legacy_item_rarities = true;
    s.held_item_visibility_in_boat = true;
    s.item_pickup_position = false;
    s.egg_snowball_particles = false;
    s.blue_void_sky = true;
    s.planar_sky_fog = true;
    s.cloud_height = true;
    s.player_void_box = true;
    s.third_person_block_animation = ThirdPersonBlockAnimation::V1_8;
    s.lock_blocking_arm_rotation = true;
    s.projectile_age_check = true;
    s.block_mining_progress = BlockMiningProgress::V1_8;
    s.disable_inventory_entity_scissor = true;
    s.block_outline_rendering = true;
    s.disable_model_whilst_sleeping = true;
    s.hit_color_armor = HitColorArmor::Unchanged;
    s.glint_affects_armor_tint = true;
    s.damage_tint_style = DamageTint::Vanilla;
    s.max_glint_properties = true;
    s.restore_particle_blending = true;
    s.held_item_arm_logic = true;
    s.flame_dimensions = true;
    s.flame_offset = false;
    s.persistent_block_outline = false;
    s.old_cloud_rendering = true;
    s.fast_grass = false;
    s.void_fog = VoidFog::Off;
    s.old_water_overlay_opacity = true;
    s.old_water_color_fog = true;
    s.disable_random_block_rotations = false;
    s.legacy_diffuse_lighting = true;
    s.legacy_lightmap = true;
    s.legacy_fog_darkness = true;
    s.legacy_splash_position = true;
}

pub(super) fn to_now(s: &mut OldAnimations) {
    s.sneak_animation = SneakAnimation::Vanilla;
    s.longer_unsneak = Unsneak::MatchSneakAnimation;
    s.cape_movement = CapeMovement::V1_13;
    s.disable_cape_lean = false;
    s.disable_cape_swing_rotation = false;
    s.cape_chestplate_translation = false;
    s.cape_sneak_position = false;
    s.backwards_walking = BackwardsWalking::Vanilla;
    s.uncap_blocking_head_rotation = false;
    s.head_rotation_interpolation = HeadRotationInterpolation::Vanilla;
    s.sneak_bobbing = SneakBobbing::Vanilla;
    s.death_limbs = false;
    s.bow_arm_movement = false;
    s.slim_arm_position = SlimArmPosition::Vanilla;
    s.damage_tilt = DamageTilt::Vanilla;
    s.offset_hurt_tilt_time = false;
    s.third_person_crosshair = ThirdPersonCrosshair::Vanilla;
    s.health_bar_flashing = HeartFlashing::V1_8;
    s.center_scrollable_list_widgets = false;
    s.list_widget_selected_border_color = false;
    s.legacy_widget_hover_text_color = false;
    s.disable_debug_hud_background = false;
    s.debug_hud_text_shadow = false;
    s.disable_camera_transparent_passthrough = false;
    s.tooltip_style_rendering = false;
    s.slot_hover_style_rendering = false;
    s.list_background_gradient = false;
    s.inventory_effects = InventoryEffects::Vanilla;
    s.panorama_rendering = false;
    s.legacy_loading_screen = false;
    s.old_chat_position = false;
    s.old_crosshair_position = false;
    s.disconnect_server_to_title_screen = false;
    s.camera_version = CameraVersion::Vanilla;
    s.thin_fishing_rod_line_thickness = false;
    s.item_glint = ItemGlint::Vanilla;
    s.armor_glint = ArmorGlint::Vanilla;
    s.potion_glint = PotionGlint::Vanilla;
    s.glint_on_item_drops_2d = true;
    s.glint_on_item_framed_2d = true;
    s.item_drops_face_camera_rotation_fix = false;
    s.dropped_items_2d = DroppedItems::Model;
    s.item_framed_2d = false;
    s.first_person_item_positions = FirstPersonItemPositions::V1_8;
    s.third_person_item_positions = ThirdPersonItemPositions::V1_8;
    s.thin_block_positions = false;
    s.skull_position = false;
    s.fishing_rod_version = FishingRodVersion::Vanilla;
    s.punching_during_usage = BlockHitting::V1_8;
    s.equip_animation_version = EquipAnimationVersion::Vanilla;
    s.disable_swing_on_use = false;
    s.drop_swing = DropSwing::Vanilla;
    s.disable_swing_on_entity_interact = false;
    s.using_texture_in_gui = UsingTextureInGUI::Vanilla;
    s.durability_bar_colors = false;
    s.legacy_item_rarities = false;
    s.held_item_visibility_in_boat = false;
    s.item_pickup_position = false;
    s.egg_snowball_particles = false;
    s.blue_void_sky = false;
    s.planar_sky_fog = false;
    s.cloud_height = false;
    s.player_void_box = false;
    s.third_person_block_animation = ThirdPersonBlockAnimation::V1_8;
    s.lock_blocking_arm_rotation = false;
    s.projectile_age_check = false;
    s.block_mining_progress = BlockMiningProgress::Vanilla;
    s.disable_inventory_entity_scissor = false;
    s.block_outline_rendering = false;
    s.disable_model_whilst_sleeping = false;
    s.hit_color_armor = HitColorArmor::Unchanged;
    s.glint_affects_armor_tint = false;
    s.damage_tint_style = DamageTint::Vanilla;
    s.max_glint_properties = false;
    s.restore_particle_blending = false;
    s.held_item_arm_logic = false;
    s.flame_dimensions = false;
    s.flame_offset = false;
    s.persistent_block_outline = false;
    s.old_cloud_rendering = false;
    s.fast_grass = false;
    s.void_fog = VoidFog::Off;
    s.old_water_overlay_opacity = false;
    s.old_water_color_fog = false;
    s.disable_random_block_rotations = false;
    s.legacy_diffuse_lighting = false;
    s.legacy_lightmap = false;
    s.legacy_fog_darkness = false;
    s.legacy_splash_position = false;
}
