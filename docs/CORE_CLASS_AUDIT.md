# Class Implementation Audit & Development Standard

> **Storage note (2026-12)**: Legacy `data/rules/*.rules.json` files were retired in commit `a202aa1` after full parity migration into modular RAW TOML books under `data/books/` and profiles under `data/profiles/*.toml`. The historical wave inventory tables below preserve the original module names for traceability; new class additions must target `data/books/` and pass `cargo run -q -p pcgen-import --bin pcgen-validate`.

## 1. Definition of Done (DoD) for Classes

Every base class or prestige class added to the native rules database (`data/books/` + `data/profiles/*.toml`) must satisfy the following **bounded 4-layer closure** without entering unbounded edge-case recursion:

1. **Layer 1 — Progression Chassis & Data (`data: recorded`)**:
   - Complete level table (`1..=max_level`), Hit Die, BAB progression (`full`, `three_quarter`, `half`), saving throw progressions (`good` / `poor`), skill points per level, class skills, and alignment/entry requirements.
   - Level-by-level `progression` rows with clear, concise feature names, rule summaries, and source locators.
2. **Layer 2 — Build & Qualification (`qualification: implemented` / `partial`)**:
   - Entry prerequisites for prestige classes (skills, feats, BAB, alignment, spellcasting/manifesting/incarnum/martial requirements) or base class alignment/deity restrictions.
   - Level-up and character builder compatibility via `/editor`, `/build`, and `/classes`.
3. **Layer 3 — Subsystem Track Progression**:
   - Spellcasting (`spell_slots`, `spells_known`, `spellcasting_ability`, `casting_type`, or `+1 level of existing spellcasting class` via `level_spellcaster_advance`), Psionics (`power_points`, `powers_known`, `maximum_power_level`), Martial Adept (`martial` maneuvers/stances), or Incarnum (`incarnum` essentia/soulmelds/binds).
4. **Layer 4 — Signature Class Features & Explicit Boundary Rule**:
   - Primary numerical bonuses (DR, natural armor, ability boosts, save bonuses, precision dice, daily/encounter resource pools) and signature class actions.
   - **Hard Stop on Open-World / Cross-Class Edge Cases**: Interactions requiring physical world simulation, item economy accounting, or open-ended DM adjudication must be documented as a concise one-sentence `Boundary:` in `coverage.note`. **Never create `*_CONTINUATION.md` files or defer compilation/testing.**
   - **Verification Rule**: Every class batch must pass `cargo check --workspace` and a targeted test in `pcgen-engine` before completion.

---

## 2. Verified Base Classes Inventory (50 Base Classes)

| Sourcebook | Classes | Rule Module | Status |
|---|---|---|---|
| **Player's Handbook (PHB I)** | Barbarian, Bard, Cleric, Druid, Fighter, Monk, Paladin, Ranger, Rogue, Sorcerer, Wizard (11) | `data/rules/core-classes.rules.json` | Verified (`class_registry`) |
| **Expanded Psionics Handbook (XPH / SRD)** | Psion, Psychic Warrior, Soulknife, Wilder (4) | `data/rules/expanded-base-classes.rules.json` | Verified (`class_registry`) |
| **Player's Handbook II (PHB II)** | Beguiler, Dragon Shaman, Duskblade, Knight (4) | `data/rules/phb2-classes.rules.json`, `data/rules/fixed-list-casters.rules.json` | Verified (`class_registry`) |
| **Complete Adventurer (CAd)** | Ninja, Scout, Spellthief (3) | `data/rules/complete-adventurer.rules.json` | Verified (`class_registry`) |
| **Complete Arcane (CAr)** | Warmage, Warlock, Wu Jen (3) | `data/rules/complete-arcane.rules.json`, `data/rules/rainbow-warweaver.rules.json` | Verified (`class_registry`) |
| **Complete Divine (CD)** | Favored Soul, Shugenja, Spirit Shaman (3) | `data/rules/complete-divine-classes.rules.json`, `data/rules/joker-classes.rules.json`, `data/rules/expanded-base-classes.rules.json` | Verified (`class_registry`) |
| **Complete Psionic (CPsi)** | Ardent, Divine Mind, Lurk, Erudite (4) | `data/rules/ardent.rules.json`, `data/rules/complete-psionic.rules.json`, `data/rules/lurk.rules.json`, `data/rules/minmax-builds.rules.json` | Verified (`class_registry`) |
| **Complete Warrior (CW)** | Hexblade, Samurai, Swashbuckler (3) | `data/rules/complete-warrior-classes.rules.json`, `data/rules/martial-classes.rules.json` | Verified (`class_registry`) |
| **Heroes of Horror (HoH)** | Archivist, Dread Necromancer (2) | `data/rules/fixed-list-casters.rules.json`, `data/rules/expanded-base-classes.rules.json` | Verified (`class_registry`) |
| **Dungeonscape (DS)** | Factotum (1) | `data/rules/expanded-base-classes.rules.json` | Verified (`class_registry`) |
| **Dragon Magic (DM)** | Dragonfire Adept (1) | `data/rules/expanded-base-classes.rules.json` | Verified (`class_registry`) |
| **Tome of Battle (ToB)** | Crusader, Swordsage, Warblade (3) | `data/rules/martial-classes.rules.json`, `data/rules/incarnum-classes.rules.json` | Verified (`martial_case`, `incarnum_case`) |
| **Miniatures Handbook** | Marshal (1) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |
| **Tome of Magic (ToM)** | Binder, Truenamer, Shadowcaster (3) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |
| **Magic of Incarnum (MoI)** | Totemist, Incarnate (2) | `data/rules/incarnum-classes.rules.json`, `data/rules/minmax-builds.rules.json` | Verified (`incarnum_case`, `minmax_builds_and_full_classes_audit`) |
| **Unearthed Arcana (UA)** | Sneak Attack Fighter (1) | `data/rules/incarnum-classes.rules.json` | Verified (`incarnum_case`) |

| **Eberron Campaign Setting (ECS)** | Artificer (1) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |

---

## 3. Verified Prestige Classes Inventory (150 Prestige Classes — Total 200 Full-Level Classes)

| Sourcebook | Prestige Classes | Rule Module | Status |
|---|---|---|---|
| **Dungeon Master's Guide (DMG / SRD)** | Arcane Archer, Arcane Trickster, Archmage, Assassin, Blackguard, Dragon Disciple, Duelist, Dwarven Defender, Eldritch Knight, Hierophant, Horizon Walker, Loremaster, Mystic Theurge, Shadowdancer, Thaumaturgist (15) | `data/rules/dmg-and-complete-prestige.rules.json` | Verified (`class_registry`) |
| **Expanded Psionics Handbook (XPH / SRD)** | Cerebremancer, Elocater, Slayer (3) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |
| **Complete Adventurer (CAd)** | Master of Many Forms (1) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |
| **Complete Arcane (CAr)** | Initiate of the Sevenfold Veil, Mage of the Arcane Order, Mindbender, Sublime Chord (4) | `data/rules/dmg-and-complete-prestige.rules.json`, `data/rules/minmax-builds.rules.json` | Verified (`class_registry`) |
| **Complete Divine (CD)** | Church Inquisitor, Contemplative, Divine Oracle, Radiant Servant of Pelor, Rainbow Servant, Sacred Exorcist, Ur-Priest (7) | `data/rules/rainbow-warweaver.rules.json`, `data/rules/joker-classes.rules.json`, `data/rules/dmg-and-complete-prestige.rules.json`, `data/rules/minmax-builds.rules.json` | Verified (`native_database`, `joker_case`, `class_registry`) |
| **Complete Mage (CM)** | Abjurant Champion, Master Specialist, Ultimate Magus, Unseen Seer (4) | `data/rules/dmg-and-complete-prestige.rules.json`, `data/rules/minmax-builds.rules.json` | Verified (`class_registry`) |
| **Complete Scoundrel (CS)** | Malconvoker (1) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |
| **Complete Warrior (CW)** | Bear Warrior, Dervish, Frenzied Berserker, Kensai, Spellsword, Warshaper (6) | `data/rules/dmg-and-complete-prestige.rules.json`, `data/rules/minmax-builds.rules.json` | Verified (`class_registry`) |
| **Races of Destiny (RoD)** | Chameleon (1) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |
| **Races of Eberron (RoE)** | Recaster (1) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |
| **Races of Stone (RoS)** | Deepwarden, Shadowcraft Mage (2) | `data/rules/minmax-builds.rules.json` | Verified (`class_registry`) |
| **Player's Guide to Faerûn (PGtF)** | Incantatrix, Spellguard of Silverymoon (2) | `data/rules/rainbow-warweaver.rules.json`, `data/rules/joker-classes.rules.json` | Verified (`native_database`, `joker_case`) |
| **Heroes of Battle (HoB)** | War Weaver (1) | `data/rules/rainbow-warweaver.rules.json` | Verified (`native_database`) |
| **Book of Exalted Deeds (BoED)** | Exalted Arcanist (1) | `data/rules/joker-classes.rules.json` | Verified (`joker_case`) |
| **Tome of Battle (ToB)** | Bloodstorm Blade, Eternal Blade, Jade Phoenix Mage, Master of Nine, Ruby Knight Vindicator (5) | `data/rules/martial-classes.rules.json`, `data/rules/minmax-builds.rules.json` | Verified (`martial_case`, `minmax_builds_and_full_classes_audit`) |
| **Tome of Magic (ToM)** | Anima Mage (1) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |
| **WotC Web Enhancement (WE)** | Swiftblade (1) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |
| **Shining South (ShS)** | Crinti Shadow Marauder (1) | `data/rules/minmax-builds.rules.json` | Verified (`martial_case`) |
| **Magic of Incarnum (MoI)** | Incandescent Champion, Umbral Disciple (2) | `data/rules/incarnum-classes.rules.json` | Verified (`incarnum_case`) |

| **Faiths of Eberron** | Planar Shepherd (1) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |
| **Complete Champion** | Fist of the Forest (1) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |
| **Lords of Madness** | Beholder Mage (1) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |
| **Complete Psionic** | Soulbow (1) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |
| **Fiendish Codex II** | Hellfire Warlock (1) | `data/rules/minmax-builds.rules.json` | Verified (`minmax_builds_and_full_classes_audit`) |

---

Wave 5 adds the following eight prestige classes (the rows above describe the preceding 64):

| Sourcebook | Prestige Classes | Rule Module | Status |
|---|---|---|---|
| Unapproachable East | Telflammar Shadowlord (6 levels) | `minmax-builds.rules.json` | Full-range chassis and feature audit |
| Magic of Faerûn | Spelldancer (5 levels) | `minmax-builds.rules.json` | Full-range chassis and feature audit |
| Complete Divine Web Enhancement | Dweomerkeeper (10 levels) | `minmax-builds.rules.json` | Full-range chassis and feature audit |
| Player's Guide to Faerûn | Hathran (10 levels) | `minmax-builds.rules.json` | Full-range chassis and feature audit |
| Shining South | Halruaan Elder (10 levels) | `minmax-builds.rules.json` | Full-range chassis and feature audit |
| Expanded Psionics Handbook | Thrallherd (10 levels) | `minmax-builds.rules.json` | Full-range chassis and feature audit |
| Lords of Madness | Sanctified Mind (6 levels) | `minmax-builds.rules.json` | Full-range chassis and feature audit |
| Complete Champion | Ordained Champion (5 levels) | `minmax-builds.rules.json` | Full-range chassis and feature audit |

Wave 6 adds eight further prestige classes, bringing the complete inventory to 80 prestige classes:

| Sourcebook | Prestige Classes | Rule Module | Status |
|---|---|---|---|
| Tome of Magic p. 139 | Noctumancer (10 levels) | `minmax-builds.rules.json` | Full-range chassis, arcane advancement and mystery-level modifier |
| Complete Scoundrel p. 52 | Master of Masks (10 levels) | `minmax-builds.rules.json` | Full-range chassis, masks and 4/10 casting |
| Complete Divine p. 41 | Geomancer (10 levels) | `minmax-builds.rules.json` | Full-range chassis, versatility, drift, ley lines and 10/10 casting |
| Complete Mage p. 70 | Lyric Thaumaturge (10 levels) | `minmax-builds.rules.json` | Full-range chassis, secrets, sonic might and 10/10 arcane casting |
| Complete Adventurer p. 47 | Fochlucan Lyrist (10 levels) | `minmax-builds.rules.json` | Full-range chassis, unbound, music and dual arcane/divine advancement |
| Weapons of Legacy p. 19 | Legacy Champion (10 levels) | `minmax-builds.rules.json` | Full-range chassis, effective stages and 8/10 casting |
| Complete Scoundrel p. 67 | Uncanny Trickster (3 levels) | `minmax-builds.rules.json` | Full-range chassis, bonus tricks and 2/3 casting |
| Complete Warrior p. 40 | Hulking Hurler (3 levels) | `minmax-builds.rules.json` | Full-range chassis, throwing tricks and heave flag |

Wave 7 preserves unique class identities: Dweomerkeeper, Telflammar Shadowlord and Thrallherd are upgrades; Crinti Shadow Marauder moves from `martial-classes.rules.json` into the MinMax module. Their previous inventory rows describe the same classes, not additional registrations.

| Sourcebook | Newly verified full-level prestige classes | Module |
|---|---|---|
| Complete Arcane p. 63 | Suel Arcanamach (10) | `minmax-builds.rules.json` |
| Complete Adventurer p. 89 | Virtuoso (10) | `minmax-builds.rules.json` |
| Complete Warrior pp. 38, 58 | Halfling Outrider (10), Master Thrower (5) | `minmax-builds.rules.json` |
| Sandstorm pp. 76, 89 | Sand Shaper (10), Walker in the Waste (10) | `minmax-builds.rules.json` |
| Complete Adventurer pp. 26, 92 | Beastmaster (10), Wild Plains Outrider (3) | `minmax-builds.rules.json` |
| Races of the Wild p. 135 | Whisperknife (10) | `minmax-builds.rules.json` |
| Complete Arcane p. 56 | Seeker of the Song (10) | `song-support.rules.json` |

The last four support classes reconcile duplicate names in the requested Wave 7 list and supply the supermount/music/throwing support referenced by its builds. Together the inventory contains **50 base + 90 prestige = 140 unique verified full-level classes**, with **62 MinMax module classes**; Seeker of the Song is audited separately through every level.

Wave 8 adds ten unique prestige classes, bringing the current inventory to **50 base + 100 prestige = 150 full-level classes**. The MinMax module now contains **72 classes and 117 feats**; the canonical fixture registry contains **48 twenty-level builds**, alongside the three diagnostic cases. All 22 new definitions use `replaces_base: false` and source keys with nonempty locators.

| Source | New class | Levels | Casting/manifesting schedule |
|---|---|---|---|
| Races of the Wild p. 108 | Arcane Hierophant | 1–10 | arcane: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10; divine: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Frostburn p. 58 | Frost Mage | 1–10 | any: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Complete Arcane p. 37 | Fatespinner | 1–5 | arcane: 1, 2, 3, 4 |
| Complete Arcane p. 68 | Wild Mage | 1–10 | arcane: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Player's Guide to Eberron p. 142 | Revenant Blade | 1–5 | None |
| Complete Warrior p. 30 | Exotic Weapon Master | 1–3 | None |
| Complete Adventurer p. 81 | Tempest | 1–5 | None |
| Complete Psionic p. 18 | Anarchic Initiate | 1–10 | psionic: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Mind's Eye Web Enhancement Constructor prestige class | Constructor | 1–10 | psionic: 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Expanded Psionics Handbook p. 155 | War Mind | 1–10 | psionic: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 |

Wave 9 registers ten further unique prestige classes: **50 base + 110 prestige = 160 full-level classes**, **82 MinMax module classes**, **129 unique MinMax feats**, and **54 canonical twenty-level builds** plus three diagnostic cases. All 22 new rules have `replaces_base: false`, registered sources and nonempty locators.

| Source | New class | Levels | Advancement schedule |
|---|---|---|---|
| Complete Arcane p. 34 | Enlightened Fist | 1–10 | arcane: 2, 3, 4, 5, 7, 8, 9, 10 |
| Expanded Psionics Handbook p. 144 | Fist of Zuoken | 1–10 | psionic: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Unapproachable East p. 31 | Runescarred Berserker | 1–10 | None |
| Complete Warrior p. 63 | Nature's Warrior | 1–5 | divine: 2, 4 |
| Five Nations p. 117 | Bone Knight | 1–10 | divine: 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Complete Divine p. 50 | Pious Templar | 1–10 | None |
| Complete Arcane p. 32 | Elemental Savant | 1–10 | any: 1, 2, 3, 4, 6, 7, 8, 9 |
| Complete Arcane p. 39 | Geometer | 1–5 | arcane: 1, 2, 3, 4, 5 |
| Complete Warrior p. 44 | Invisible Blade | 1–5 | None |
| Stormwrack p. 65 | Scarlet Corsair | 1–10 | None |

Wave 10 brings the current verified inventory to **50 base + 120 prestige = 170 full-level classes**, **92 MinMax module classes**, **141 unique MinMax feats**, and **60 canonical twenty-level builds + 3 diagnostic cases = 63 cases**. All ten new classes and twelve feats use `replaces_base: false` and sourced locators.

| Source | New class | Levels | Advancement schedule |
|---|---|---|---|
| Player's Guide to Faerun p. 71 | Shadow Adept | 1–10 | any: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Dragon Magic p. 55 | Wyrm Wizard | 1–10 | arcane: 1, 3, 4, 5, 7, 8, 9, 10 |
| Complete Divine p. 65 | Stormlord | 1–10 | divine: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Player's Guide to Faerun p. 57 | Hammer of Moradin | 1–10 | None |
| Frostburn p. 60 | Frostrager | 1–5 | None |
| Magic of Incarnum p. 155 | Totem Rager | 1–10 | None |
| Complete Warrior p. 68 | Order of the Bow Initiate | 1–10 | None |
| Races of Stone p. 101 | Cragtop Archer | 1–5 | None |
| Complete Adventurer p. 69 | Nightsong Enforcer | 1–10 | None |
| Complete Adventurer p. 44 | Exemplar | 1–10 | None |

Wave 11 brings the current verified inventory to **50 base + 130 prestige = 180 full-level classes**, **102 MinMax module classes**, **153 unique MinMax feats**, and **66 canonical twenty-level builds + 3 diagnostic cases = 69 cases**. All ten new classes and twelve feats use `replaces_base: false` and registered source locators.

| Source | New class | Levels | Advancement schedule |
|---|---|---|---|
| Magic of Incarnum p. 126 | Ironsoul Forgemaster | 1–10 | None |
| Magic of Incarnum p. 136 | Sapphire Hierarch | 1–10 | divine: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Magic of Incarnum p. 142 | Soulcaster | 1–10 | arcane: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Complete Divine p. 59 | Sacred Fist | 1–10 | divine: 1, 2, 3, 5, 6, 7, 9, 10 |
| Complete Warrior p. 82 | Tattooed Monk | 1–10 | None |
| Five Nations p. 65 | Knight Phantom | 1–10 | arcane: 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Complete Divine p. 48 | Hospitaler | 1–10 | divine: 1, 2, 4, 5, 7, 8, 10 |
| Complete Warrior p. 19 | Cavalier | 1–10 | None |
| Complete Arcane p. 26 | Blood Magus | 1–10 | arcane: 2, 3, 4, 6, 7, 8, 9, 10 |
| Complete Arcane p. 19 | Acolyte of the Skin | 1–10 | arcane: 2, 4, 6, 8, 10 |

Wave 12 brings the current verified inventory to **50 base + 140 prestige = 190 full-level classes**, **112 MinMax module classes**, **165 unique MinMax feats**, and **72 canonical twenty-level builds + 3 diagnostic cases = 75 cases**. All ten new classes and twelve feats use `replaces_base: false` and registered source locators.

| Source | New class | Levels | Advancement schedule |
|---|---|---|---|
| Complete Arcane p. 41 | Green Star Adept | 1–10 | arcane: 2, 4, 6, 8, 10 |
| Five Nations p. 122 | Silver Pyromancer | 1–5 | arcane: 2, 3, 4, 5 |
| Stormwrack p. 72 | Stormcaster | 1–10 | any: 1, 2, 3, 4, 6, 7, 8, 9, 10 |
| Stormwrack p. 74 | Wavekeeper | 1–10 | divine: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Complete Adventurer p. 39 | Dread Pirate | 1–10 | None |
| Stormwrack p. 56 | Legendary Captain | 1–10 | None |
| Complete Adventurer p. 28 | Bloodhound | 1–10 | None |
| Complete Warrior p. 24 | Dark Hunter | 1–5 | None |
| Tome of Magic p. 221 | Brimstone Speaker | 1–10 | +floor(4 × class level / 5) evolving-mind known |
| Tome of Magic p. 226 | Fiendbinder | 1–10 | +floor(4 × class level / 5) evolving-mind known |

Wave 13 reaches **50 base + 150 prestige = 200 verified full-level classes**, **122 MinMax module classes**, **177 unique MinMax feats**, and **78 canonical twenty-level builds + 3 diagnostic cases = 81 cases**. All ten new prestige classes and twelve feats use `replaces_base: false` and registered source locators.

| Source | New class | Levels | Advancement schedule |
|---|---|---|---|
| Complete Divine p. 63 | Shining Blade of Heironeous | 1–10 | divine: 2, 4, 6, 8, 10 |
| Faiths and Pantheons p. 210 | Windwalker | 1–10 | divine: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Eberron Campaign Setting p. 76 | Exorcist of the Silver Flame | 1–10 | divine: 2, 3, 4, 5, 6, 7, 8, 9, 10 |
| Magic of Eberron p. 53 | Alchemist Savant | 1–5 | any: 1, 2, 3, 4, 5 |
| Complete Psionic p. 58 | Flayerspawn Psychic | 1–10 | psionic: 2, 4, 5, 7, 8, 10 |
| Complete Psionic p. 52 | Ectopic Adept | 1–5 | psionic: 2, 3, 4, 5 |
| Magic of Eberron p. 79 | Quori Mindhunter | 1–5 | psionic: 1, 2, 3, 4 |
| Complete Warrior p. 25 | Darkwood Stalker | 1–10 | None |
| Complete Warrior p. 62 | Mindspy | 1–5 | None |
| Eberron Campaign Setting p. 83 | Master Inquisitive | 1–5 | None |

## 4. Verified MinMax Forum / CharOp 20-Level Builds & Feats (78 Canonical Builds + 3 Diagnostic Cases)

| Case ID | Build Name & 20-Level Progression | Key Mechanics & Feats Audited | Status |
|---|---|---|---|
| `sorcadin` | **The Classic Sorcadin**: `Paladin 2 / Sorcerer 4 / Spellsword 1 / Abjurant Champion 5 / Sacred Exorcist 8` | BAB +16 (4 iteratives), 18th-level Sorcerer spellcasting (9th-level spells), CL 20 via `Practiced Spellcaster (Sorcerer)`, Divine Grace (+CHA saves), Abjurant Armor +5, Ignore ASF 10%, Turn Undead, `Arcane Strike`, `Divine Might`, `Minor Shapeshift`, `Persistent Spell` | Verified (`minmax_builds_and_full_classes_audit`) |
| `ubercharger` | **The Frenzied Ubercharger**: `Barbarian 2 / Fighter 2 / Warblade 4 / Frenzied Berserker 10 / Horizon Walker 2` | Full BAB +20, Frenzy +10 STR (5/day), Deathless Frenzy, Tireless Frenzy + Desert Terrain Mastery fatigue immunity, Supreme Power Attack (4:1), `Power Attack`, `Cleave`, `Destructive Rage`, `Intimidating Rage`, `Improved Bull Rush`, `Leap Attack`, `Shock Trooper`, `Extra Rage`, `Steadfast Determination` | Verified (`minmax_builds_and_full_classes_audit`) |
| `swift-hunter` | **The Swift Hunter**: `Scout 4 / Ranger 16` | BAB +19, `Swift Hunter` stacking Scout + Ranger for effective Skirmish level 20 (5d6/+5 AC) and Favored Enemy level 20, `Improved Skirmish` (+2d6/+2 AC -> 7d6/+7 AC), `Greater Manyshot`, `Travel Devotion` | Verified (`minmax_builds_and_full_classes_audit`) |
| `ultimate-magus` | **The Beguiler/Wizard Ultimate Magus**: `Beguiler 1 / Wizard 4 / Ultimate Magus 10 / Archmage 5` | Dual `ArcanePrepared` + `ArcaneSpontaneous` progression; `Practiced Spellcaster (Beguiler)` steers UM L1/L4 into Wizard -> 18th-level Wizard (9th-level spells, CL 22) + 9th-level Beguiler + Arcane Spell Power +4, `Arcane Thesis` | Verified (`minmax_builds_and_full_classes_audit`) |
| `killer-gnome` | **The Killer Gnome**: Gnome `Wizard 3 / Master Specialist 4 / Shadowcraft Mage 5 / Archmage 3 / Incantatrix 5` | 20/20 Wizard casting, Cloak of Shadow 40%, Silent/Extended Illusion, Shadow Illusion + Powerful Shadow Magic (+20% reality), `Spell Focus (Illusion)`, `Heighten Spell`, `Earth Sense`, `Earth Spell`, `Signature Spell` | Verified (`minmax_builds_and_full_classes_audit`) |
| `ur-theurge` | **The Ur-Theurge**: `Wizard 5 / Mindbender 1 / Ur-Priest 2 / Mystic Theurge 8 / Archmage 4` | Dual 9th-level Arcane (`Wizard` 18) & 9th-level Divine (`Ur-Priest` 10 from Cleric list), Mindbender 100 ft Telepathy + `Mindsight`, `Iron Will`, `Spell Focus (Evil)`, `Practiced Spellcaster (Ur-Priest)`, `Twin Spell` | Verified (`minmax_builds_and_full_classes_audit`) |
| `ruby-knight-windicator` | **The Ruby Knight Windicator**: `Cleric 4 / Crusader 1 / Ruby Knight Vindicator 10 / Sacred Exorcist 5` | BAB +17 (4 iteratives), 17th-level Cleric casting (9th-level spells, CL 20 with `Practiced Spellcaster`), Crusader Initiator Level 15 (8th-level maneuvers), Divine Impetus + Divine Recovery + Turn Undead, `Divine Metamagic`, `Persistent Spell`, `Extra Granted Maneuver` | Verified (`minmax_builds_and_full_classes_audit`) |
| `king-of-smack` | **The King of Smack**: `Psychic Warrior 10 / Slayer 10` | BAB +17 (4 iteratives), 19th-level Psychic Warrior manifesting (6th-level powers, ML 20 with `Practiced Manifester`), Slayer Favored Enemy +8, Cerebral Blind & Immunity, `Rapidstrike`, `Improved Rapidstrike`, `Robilar's Gambit`, `Karmic Strike`, `Overchannel`, `Linked Power` | Verified (`minmax_builds_and_full_classes_audit`) |
| `mailman` | **The Mailman**: `Sorcerer 6 / Mindbender 1 / Incantatrix 10 / Archmage 3` | 20/20 Sorcerer casting, Improved Metamagic (-1 metamagic cost), Instant Metamagic 2/day, Mindbender 100 ft Telepathy + `Mindsight`, Arcane Reach + Mastery of Shaping, `Arcane Thesis`, `Practical Metamagic`, `Easy Metamagic`, `Twin Spell`, `Energy Admixture`, `Split Ray`, `Ocular Spell`, `Invisible Spell` | Verified (`minmax_builds_and_full_classes_audit`) |
| `rainbow-warsnake` | **The Rainbow Warsnake**: `Warmage 6 / Rainbow Servant 10 / Sacred Exorcist 1 / Abjurant Champion 3` | Spontaneous Warmage casting (CL 20 with `Practiced Spellcaster`) with full Cleric spell list access (`Rainbow Servant 10`), Turn Undead + DMM (`Persistent Spell`), Extra Domains (Good/Air/Law), Abjurant Armor +3, `Extra Turning`, `Versatile Spellcaster`, `Reach Spell` | Verified (`minmax_builds_and_full_classes_audit`) |
| `jade-phoenix-gish` | **The Jade Phoenix Gish**: `Wizard 5 / Crusader 1 / Jade Phoenix Mage 10 / Abjurant Champion 4` | BAB +17 (4 iteratives), 17th-level Wizard casting (9th-level spells, CL 20 with `Practiced Spellcaster`), Crusader Initiator Level 15 (8th-level maneuvers), Arcane Wrath, Mystic Phoenix Stance (DR 10/evil), Empowering Strike, Quickening Strike, Emerald Immolation, `Adaptive Style`, `Arcane Strike` | Verified (`minmax_builds_and_full_classes_audit`) |
| `codzilla-dmm-cleric` | **The CoDzilla (DMM Persist Cleric)**: `Cleric 5 / Divine Oracle 2 / Radiant Servant of Pelor 5 / Contemplative 8` | 20/20 Cleric casting (9th-level spells, CL 20), Prescient Sense (Evasion in heavy armor), 5 Domains (2 Base + Oracle + Radiant Servant + 2 Contemplative), Supreme/Empower/Maximize Healing, Contemplative SR 23 + Wholeness 32 HP, Turn Undead + DMM (`Persistent Spell`), `Extra Turning`, `Reach Spell` | Verified (`minmax_builds_and_full_classes_audit`) |
| `anima-mage` | **The Anima-Incantatrix**: `Binder 1 / Wizard 3 / Anima Mage 10 / Incantatrix 6` | 19/20 Wizard casting (9th-level spells, CL 19), Effective Soul Binding Level 13 (`Binder 1 + Anima Mage 10 + Improved Binding 2`), Vestige Metamagic 3/day + Vestige Casting + Incantatrix Metamagic Effect, `Persistent Spell`, `Twin Spell`, `Arcane Thesis` | Verified (`minmax_builds_and_full_classes_audit`) |
| `bear-warrior-warshaper` | **The MoMF / Warshaper Shifter**: `Druid 5 / Master of Many Forms 7 / Warshaper 5 / Druid +3` | BAB +14, Extraordinary Wild Shape (gains Ex qualities of Humanoid/Giant/Monstrous Humanoid/Fey/Vermin/Aberration/Plant forms up to Huge), Morphic Immunities (stun/crit immune), Morphic Body (+4 STR, +4 CON), Morphic Reach (+5 ft), Morphic Fast Healing 2, `Natural Spell`, `Assume Supernatural Ability` | Verified (`minmax_builds_and_full_classes_audit`) |
| `chameleon-factotum` | **The Factotum / Chameleon Jack of All Trades**: `Factotum 8 / Chameleon 10 / Warblade 2` | BAB +15, Factotum 8 Cunning Surge + 9 Inspiration Points (`2x Font of Inspiration`), Chameleon Dual Focus (simultaneous 6th-level Arcane & Divine spells at CL 20), Aptitude Bonus +6, Ability Boon +6, Floating Bonus Feat, `Able Learner`, `Knowledge Devotion` | Verified (`minmax_builds_and_full_classes_audit`) |
| `daring-outlaw-dervish` | **The Daring Outlaw Dervish**: `Rogue 4 / Swashbuckler 6 / Dervish 10` | BAB +19 (4 iteratives), `Daring Outlaw` stacking Rogue 4 + Swashbuckler 6 for +5d6 Sneak Attack, Dervish Dance +5 hit/damage (5/day), Dervish AC Bonus +3, A Thousand Cuts, full TWF line | Verified (`minmax_builds_and_full_classes_audit`) |
| `cerebremancer-theurge` | **The Arcane-Psionic Cerebremancer**: `Wizard 3 / Psion 3 / Cerebremancer 10 / Archmage 4` | Dual 9th-level Arcane (`Wizard` 17, CL 20 with `Practiced Spellcaster`) & 7th-level Psionics (`Psion` 13, ML 17 with `Practiced Manifester`), `Overchannel`, `Talented`, `Linked Power` | Verified (`minmax_builds_and_full_classes_audit`) |
| `swiftblade-gish` | **The Perpetual Swiftblade Gish**: `Wizard 6 / Swiftblade 10 / Abjurant Champion 4` | BAB +17 (4 iteratives), 16th-level Wizard casting (8th-level spells, CL 20 with `Practiced Spellcaster`), Blurred Alacrity 50% miss chance, Fortified Hustle (Ex Haste), Perpetual Options (extra standard action every round), Innervated Speed (Ex Time Stop), Abjurant Armor +4 | Verified (`minmax_builds_and_full_classes_audit`) |
| `planar-shepherd` | **The Planar Shepherd**: `Druid 5 / Planar Shepherd 10 / Contemplative 5` | Druid casting 20, planar bubble 3/day, Ex/Sp/Su wild shape | Verified (`minmax_builds_and_full_classes_audit`) |
| `hellfire-glaivelock` | **The Hellfire Glaivelock**: `Binder 1 / Warlock 8 / Mindbender 1 / Hellfire Warlock 3 / Warlock +7` | Hellfire +6d6, shield, telepathy 100 ft, Mindsight; Naberius recovery is boundary-scoped | Verified (`minmax_builds_and_full_classes_audit`) |
| `blastificer` | **The Tier-1 Blastificer**: `Artificer 20` | Craft reserve 400, creation level 22, metamagic trigger/completion | Verified (`minmax_builds_and_full_classes_audit`) |
| `bear-fist-brawler` | **The Fist of the Forest Bear Warrior**: `Barbarian 4 / Fighter 2 / Fist of the Forest 3 / Bear Warrior 10 / Warshaper 1` | BAB +19, CON-to-AC, bear STR +20/CON +8, morphic immunities | Verified (`minmax_builds_and_full_classes_audit`) |
| `soulbow-zen-archer` | **The Zen Soulbow**: `Soulknife 2 / Psychic Warrior 3 / Soulbow 10 / Slayer 5` | BAB +15, mind arrow +4, WIS damage, phase arrow | Verified (`minmax_builds_and_full_classes_audit`) |
| `malconvoker-summoner` | **The Master Malconvoker**: `Wizard 5 / Master Specialist 1 / Malconvoker 9 / Archmage 5` | Wizard casting 19, CL 20, Fiendish Legion +1 creature | Verified (`minmax_builds_and_full_classes_audit`) |
| `dweomerkeeper-cheater` | `Cleric 5 / Divine Oracle 2 / Sacred Exorcist 1 / Divine Oracle +2 / Dweomerkeeper 10` | Cleric casting 20, supernatural uses 4, mantles 5, metamagic reduction 1 | Bounded numerical audit; see entry limits below |
| `spelldancer-persister` | `Wizard 5 / Incantatrix 4 / Spelldancer 5 / Incantatrix +6` | Wizard casting 20, spelldance active, improved metamagic reduction 1 | Bounded numerical audit; see entry limits below |
| `ordained-holy-warrior` | `Cleric 4 / Ordained Champion 5 / Fighter 1 / Ruby Knight Vindicator 10` | BAB +19, Cleric casting 15 / CL 19, channel spell and swift war casting | Bounded numerical audit; see entry limits below |
| `halruaan-circle-archmage` | `Wizard 5 / Halruaan Elder 10 / Archmage 5` | Wizard casting 20; Adroit Casting 4; circle leader; early-entry evidence missing | Bounded numerical audit; see entry limits below |
| `thrallherd-overlord` | `Psion 10 / Thrallherd 10` | Psion progression 18 / ML 20; score bonus 10; two thralls | Bounded numerical audit; see entry limits below |
| `diplomancer-aura-king` | `Marshal 4 / Dragon Shaman 4 / Paladin 2 / Crusader 10` | BAB +18; minor auras 2, major bonus 1, grant move 1/day | Bounded numerical audit; see entry limits below |
| `sublime-fochlucan-lyrist` | **The Dual-9s Fochlucan Lyrist**: `Rogue 2 / Bard 2 / Druid 6 / Sublime Chord 1 / Fochlucan Lyrist 9` | Sublime Chord casting 10 (9th-level slots), Druid casting 15 (8th-level slots), music advancement 9; actual BAB +15 | Bounded numerical audit; acquisition limits below |
| `dragonfire-snowflake-bard` | **The Dragonfire Snowflake Bardblade**: `Bard 8 / Lyric Thaumaturge 6 / Warblade 6` | Permitted alternative; Bard casting 14, spell secrets 2, sonic might 1; 22 music uses with two Extra Music selections | Bounded numerical audit; acquisition limits below |
| `noctumancer-shadow-lord` | **The Dual-9s Noctumancer**: `Wizard 3 / Shadowcaster 3 / Noctumancer 10 / Archmage 4` | Permitted alternative; Wizard casting 17 / CL 20 (9th-level slots), mystery level 13, counterspell 3/day, vortex active | Bounded numerical audit; acquisition limits below |
| `spell-to-power-erudite` | **The Spell-to-Power Erudite**: `Erudite 20` | Permitted alternative; ML 20, base PP 343, unique powers/day 11, max power level 9, bonus feat slots 5; spell conversion requires explicit acquisition | Bounded numerical audit; acquisition limits below |
| `hulking-bloodstorm-hurler` | **The Hulking Bloodstorm Hurler**: `Barbarian 2 / Fighter 2 / Warblade 3 / Hulking Hurler 3 / Bloodstorm Blade 10` | BAB +20, really throw anything, overburdened heave, thunderous throw, lightning ricochet and blade storm | Bounded numerical audit; acquisition limits below |
| `uncanny-legacy-hellfire` | **The Uncanny Legacy Hellfire Warlock**: `Binder 1 / Warlock 6 / Uncanny Trickster 2 / Hellfire Warlock 3 / Uncanny Trickster +1 / Legacy Champion 7` | Native hellfire +6d6, Trickster stages 2, Legacy stages 5; optional ruling adds 14d6 for total 20d6 | Bounded numerical audit; acquisition limits below |
| `dweomerkeeper-supernatural-spell` | `Wizard 1 / Cleric 3 / Mystic Theurge 6 / Dweomerkeeper 10` | Cleric casting 19 (9th-level slots); mantles 5, supernatural uses 4, cloak reduction 1 | Bounded numerical audit; see Wave 7 boundaries |
| `suel-arcanamach-virtuoso` | `Paladin 2 / Duskblade 4 / Suel Arcanamach 4 / Abjurant Champion 5 / Sublime Chord 1 / Virtuoso 4` | Suel failure reduction 10%, tenacious +6, extended spells; Virtuoso uses 4 and sustaining song; Abjurant Armor +5; loses Virtuoso L1 casting | Bounded numerical audit; see Wave 7 boundaries |
| `shadow-pouncer-shadowlord` | `Swordsage 2 / Fighter 2 / Master Thrower 5 / Crinti Shadow Marauder 5 / Telflammar Shadowlord 6` | BAB +15; throw tricks 3, weak spot, both pounce flags, shadow jump 120 ft, death attack; first prestige entry remains Needs Ruling | Bounded numerical audit; see Wave 7 boundaries |
| `supermount-halfling-outrider` | `Paladin 5 / Beastmaster 1 / Wild Plains Outrider 3 / Halfling Outrider 10 / Ranger 1` | BAB +20; mount advancement +10, defensive riding +4, full mounted attack; Beastmaster effective druid level 4 | Bounded numerical audit; see Wave 7 boundaries |
| `sand-shaper-dry-lich` | `Wizard 3 / Cleric 3 / Geomancer 2 / Sand Shaper 2 / Walker in the Waste 10` | Desert Insight 25, desiccating touch 5d6, sand golem and dry lich flags, searing resistance flag; Alternative Source Spell entry requires evidence | Bounded numerical audit; see Wave 7 boundaries |
| `thrallherd-mind-controller` | `Psion 10 / Thrallherd 10` | Psion progression 18 / ML 20 with Practiced Manifester; 280 base PP plus 50 INT bonus; two thralls, superior dominate, Mindsight 100 ft | Bounded numerical audit; see Wave 7 boundaries |
| `arcane-hierophant-theurge` | `Druid 3 / Wizard 3 / Mystic Theurge 4 / Arcane Hierophant 10` | BAB +12; Druid and Wizard progression 17 / CL 20, both ninth-level slots; companion-familiar 10, channel uses 5 | Recorded entry prerequisites verified; bounded feature execution |
| `frost-mage-cryomancer` | `Wizard 5 / Frost Mage 10 / Archmage 5` | BAB +9; Wizard progression 20 / CL 20; armor +4, knowledge rank 4, cold immunity | Recorded entry prerequisites verified; bounded feature execution |
| `wild-fatespinner-savant` | `Wizard 5 / Wild Mage 10 / Fatespinner 5` | BAB +9; Wizard progression 19 / CL 20; deflector 3, spin 5, seal penalty 10 | Recorded entry prerequisites verified; bounded feature execution |
| `revenant-tempest-whirlwind` | `Ranger 6 / Exotic Weapon Master 3 / Revenant Blade 5 / Tempest 5 / Fighter 1` | BAB +20; stunts 3, ancestry 3, giant slayer +4, tempest defense +3 | Recorded entry prerequisites verified; bounded feature execution |
| `anarchic-constructor-savant` | `Psion 5 / Anarchic Initiate 10 / Constructor 5` | BAB +12; Psion progression 19 / ML 20; 311 base PP, 361 with INT bonus; complete breach | Recorded entry prerequisites verified; bounded feature execution |
| `warmind-sweeping-slayer` | `Ranger 2 / Psychic Warrior 4 / War Mind 10 / Slayer 4` | BAB +19; Psychic Warrior progression 17 / ML 20, sixth-level powers; chains +4, DR 3, sweep flag, force 10 dice | Recorded entry prerequisites verified; bounded feature execution |
| `enlightened-fist-carmendine` | `Monk 2 / Wizard 4 / Enlightened Fist 10 / Abjurant Champion 4` | BAB +14; Wizard progression 16 / CL 20, eighth-level slots; hold ray, arcane fist and rejuvenation; Abjurant Armor +4 | Bounded numerical and historical entry audit |
| `tashalatora-zuoken-monk` | `Monk 2 / Psychic Warrior 8 / Fist of Zuoken 10` | BAB +14; Psychic Warrior progression 18 / ML 20, sixth-level powers; Zuoken known-power limit 20 and monk contribution 10 | Bounded numerical and historical entry audit |
| `runescarred-natures-warrior` | `Barbarian 1 / Druid 4 / Nature's Warrior 5 / Runescarred Berserker 10` | BAB +19; Druid progression 6; nature armaments 3, wild-shape contribution 5, runescar level 5 and seven scars | Bounded numerical and historical entry audit |
| `bone-knight-templar` | `Paladin 2 / Cleric 4 / Pious Templar 4 / Bone Knight 10` | BAB +16; Cleric progression 13 / CL 17, seventh-level slots; mettle, DR 1, banner +2, undead immunity and death-strike flags | Bounded numerical and historical entry audit |
| `geometer-elemental-savant` | `Wizard 5 / Elemental Savant 10 / Geometer 5` | BAB +9; Wizard progression 18 / CL 20, ninth-level slots; resistance 20, focus +2, penetration +4 and single-page glyph flags | Bounded numerical and historical entry audit |
| `invisible-scarlet-corsair` | `Rogue 3 / Fighter 2 / Invisible Blade 5 / Scarlet Corsair 10` | BAB +19; dagger sneak attack 3d6, corsair sneak attack 3d6, Craven +20, free feint and fear flags | Bounded numerical and historical entry audit |
| `shadow-adept-wyrm-wizard` | `Wizard 5 / Shadow Adept 10 / Wyrm Wizard 5` | ShadowAdeptDefenseFeatCount = 3; ShadowAdeptShieldOfShadowsACBonus = 4; ShadowAdeptMetamagicFeatBonus = 2 | Historical entries and numerical thresholds verified |
| `stormlord-hammer-moradin` | `Cleric 5 / Stormlord 10 / Hammer of Moradin 5` | StormlordEnhancedJavelinsBonus = 3; StormlordElectricityResistance = 30; StormlordShockingBurstJavelinActive = 1 | Historical entries and numerical thresholds verified |
| `frostrager-totem-rager` | `Barbarian 3 / Totemist 4 / Frostrager 5 / Totem Rager 8` | FrostragerOneTwoPunchExtraAttack = 1; FrostragerColdDamageDice = 2; FrostragerNaturalArmorBonus = 6 | Historical entries and numerical thresholds verified |
| `cragtop-bow-initiate` | `Ranger 6 / Order of the Bow Initiate 9 / Cragtop Archer 5` | OrderOfTheBowRangedPrecisionDice = 5; OrderOfTheBowCloseCombatShotNoAoO = 1; OrderOfTheBowExtendedPrecisionFeet = 30 | Historical entries and numerical thresholds verified |
| `nightsong-exemplar-infiltrator` | `Rogue 7 / Nightsong Enforcer 8 / Exemplar 5` | NightsongEnforcerSneakAttackDice = 3; NightsongEnforcerTeamworkBonus = 4; NightsongEnforcerOpportunistActive = 1 | Historical entries and numerical thresholds verified |
| `midnight-wyrm-savant` | `Wizard 6 / Wyrm Wizard 10 / Shadow Adept 4` | WyrmWizardSpellResearchCount = 3; WyrmWizardKnowledgeOfTheWyrmBonus = 10; WyrmWizardDraconicSusurrusDCBonus = 2 | Historical entries and numerical thresholds verified |
| `sapphire-forgemaster-hierarch` | `Cleric 3 / Incarnate 2 / Sapphire Hierarch 10 / Ironsoul Forgemaster 5` | SapphireHierarchSmiteChaosUses = 4; SapphireHierarchFavoredOfTheEidolonSR = 20; SapphireHierarchDamageReductionLaw = 6 | Historical entries and numerical thresholds verified |
| `soulcaster-blood-magus` | `Wizard 5 / Soulcaster 10 / Blood Magus 5` | SoulcasterArcaneInvestmentBonusDC = 2; SoulcasterMagicalDistillationMaxEssentia = 3; SoulcasterChakraBindsUnlockedTier = 2 | Historical entries and numerical thresholds verified |
| `sacred-fist-tattooed-monk` | `Monk 2 / Cleric 4 / Sacred Fist 10 / Tattooed Monk 4` | SacredFistMonkProgressionLevel = 10; SacredFistSacredFlameUses = 2; SacredFistInnerArmorBonus = 4 | Historical entries and numerical thresholds verified |
| `knight-phantom-cavalier` | `Paladin 2 / Wizard 4 / Knight Phantom 10 / Cavalier 4` | KnightPhantomPhantomSteedAspectTier = 4; KnightPhantomBonusFeats = 2; KnightPhantomIncorporealGazeActive = 1 | Historical entries and numerical thresholds verified |
| `hospitaler-cavalier-champion` | `Paladin 4 / Cleric 2 / Hospitaler 8 / Cavalier 6` | HospitalerBonusFeats = 2; HospitalerLayOnHandsStackLevel = 8; HospitalerRemoveDiseaseWeeklyUses = 2 | Historical entries and numerical thresholds verified |
| `blood-magus-skin-acolyte` | `Wizard 5 / Blood Magus 10 / Acolyte of the Skin 5` | BloodMagusBloodComponentCasterLevelBonus = 1; BloodMagusScarificationSlotCount = 5; BloodMagusDurableCastingConcentrationBonus = 10 | Historical entries and numerical thresholds verified |
| `green-star-silver-pyromancer` | `Wizard 5 / Silver Pyromancer 5 / Green Star Adept 10` | GreenStarAdeptSavvyCasterLevelBonus = 5; GreenStarAdeptDamageReductionAdamantine = 10; GreenStarAdeptNaturalArmorBonus = 8 | Historical entries and numerical thresholds verified |
| `stormcaster-wavekeeper-tempest` | `Druid 5 / Stormcaster 10 / Wavekeeper 5` | StormcasterThunderclapStunActive = 1; StormcasterStormSpellCasterLevelBonus = 2; StormcasterElectricityResistance = 30 | Historical entries and numerical thresholds verified |
| `dread-pirate-legendary-captain` | `Rogue 4 / Fighter 1 / Dread Pirate 10 / Legendary Captain 5` | DreadPirateSeamanshipBonus = 6; DreadPirateFearsomeReputationBonus = 6; DreadPirateAcrobaticChargeActive = 1 | Historical entries and numerical thresholds verified |
| `bloodhound-dark-hunter` | `Ranger 5 / Bloodhound 10 / Dark Hunter 5` | BloodhoundMaxMarksCount = 3; BloodhoundMarkBonus = 5; BloodhoundSwiftTrackerActive = 1 | Historical entries and numerical thresholds verified |
| `brimstone-fiendbinder-truenamer` | `Truenamer 5 / Brimstone Speaker 10 / Fiendbinder 5` | TruenamerEvolvingMindKnown = 17; BrimstoneSpeakerDelightOfBrimstoneFireDice = 4; BrimstoneSpeakerTongueOfFireUses = 3 | Historical entries and numerical thresholds verified |
| `fiendbinder-brimstone-overlord` | `Truenamer 5 / Fiendbinder 10 / Brimstone Speaker 5` | TruenamerEvolvingMindKnown = 17; FiendbinderBindFiendMaxCR = 14; FiendbinderGiftOfTheFiendCount = 3 | Historical entries and numerical thresholds verified |
| `shining-blade-exorcist` | `Paladin 1 / Cleric 4 / Exorcist of the Silver Flame 5 / Shining Blade of Heironeous 10` | ExorcistSilverFlameWeaponOfGoodTier = 2; ExorcistSilverFlameResistFiendishLureBonus = 4; ExorcistSilverFlameDetectThoughtsActive = 1 | Historical entries and numerical thresholds verified |
| `windwalker-darkwood-stalker` | `Ranger 3 / Druid 3 / Windwalker 10 / Darkwood Stalker 4` | WindwalkerAirAndColdResistance = 15; WindwalkerWindsongBonus = 3; WindwalkerFlightSpeedFeet = 100 | Historical entries and numerical thresholds verified |
| `alchemist-savant-exorcist` | `Cleric 5 / Alchemist Savant 5 / Exorcist of the Silver Flame 10` | AlchemistSavantEfficientAlchemyFactor = 3; AlchemistSavantBrewSpellvialMaxSpellLevel = 3; AlchemistSavantPoisonResistanceBonus = 4 | Historical entries and numerical thresholds verified |
| `flayerspawn-ectopic-adept` | `Psion 5 / Flayerspawn Psychic 10 / Ectopic Adept 5` | FlayerspawnPsychicIllithidBonusFeats = 4; FlayerspawnPsychicIllithidBlastBonusUses = 3; EctopicAdeptResilientCreationHPBonus = 5 | Historical entries and numerical thresholds verified |
| `quori-mindhunter-ectopic` | `Psion 5 / Quori Mindhunter 5 / Ectopic Adept 5 / Flayerspawn Psychic 5` | QuoriMindhunterQuoriDreadBonus = 3; QuoriMindhunterNightmareTouchDice = 1; QuoriMindhunterRebukeQuoriActive = 1 | Historical entries and numerical thresholds verified |
| `mindspy-master-inquisitive` | `Ranger 2 / Rogue 4 / Master Inquisitive 5 / Mindspy 5 / Darkwood Stalker 4` | MasterInquisitiveBonusFeats = 2; MasterInquisitiveContactCount = 2; MasterInquisitiveDiscernLiesActive = 1 | Historical entries and numerical thresholds verified |
| `joker` | **The Joker** (Diagnostic Counterexample) | Rejects arcane-only prestige advancements targeting divine Favored Soul | Verified (`joker_case`) |
| `shadow-pounce` | **Shadow Pounce** (Crinti / Ruby Knight Vindicator) | Evaluates Shadow Pounce + Divine Impetus action economy | Verified (`martial_case`) |
| `warforged-umbral` | **Warforged Umbral Disciple** | Evaluates Incarnum essentia pool & multiclass BAB | Verified (`incarnum_case`) |

Wave 4 registers 69 MinMax feats and audits 32 module classes through every class level. Numerical resource formulas follow the Wave 4 bounded specification; planar traits, item economy, racial entry and encounter-dependent interactions are recorded as `Boundary:` notes in class coverage.


Historical Wave 5 baseline: **81 MinMax module feats**, audits **42 module classes** through all levels, and brings the database to **48 base + 72 prestige = 120 classes**, with **30 forum builds + 3 diagnostic cases**. All ten new classes and twelve new feats use `replaces_base: false`.

The Wave 5 chassis and feature formulas intentionally implement the requested bounded specification, including Telflammar Shadowlord d8, Spelldancer medium BAB/strong Reflex, and Thrallherd advancement at 1, 2, 4–9. These are specification choices rather than a claim that every source printing agrees. Class rows carry source locators and a one-sentence `Boundary:` note.

Acquisition errors and missing evidence are separate audit categories. Zero `acquisition.errors()` does **not** certify complete entry legality or feat-slot allocation. Dweomerkeeper and Spelldancer retain the requested class totals but reorder entry to respect skill-rank caps. The Halruaan case preserves Wizard 5 and explicitly reports missing fourth-level spell entry evidence; its CL 40 circle is a campaign assumption, not an unconditional caster-level bonus. Ordained Champion's proposed BAB +18 is corrected to the actual +19 (3 + 5 + 1 + 10); martial entry and War-domain/reserve conditions remain explicit boundaries. Thrallherd uses the permitted Psion 10 alternative. Supernatural spell costs, dance fatigue, follower control and aura recipients are not silently simulated.


Wave 6 brings the native full-level inventory to **50 base + 80 prestige = 130 classes**, including **52 MinMax module classes**, **93 MinMax module feats**, and **36 twenty-level forum builds + 3 diagnostic cases**. The full-range class audit checks HD, BAB, all three saves and every progression row. Each new class includes `define_variable`, `magic.feature_values`, sourced level rows and a concise `Boundary:` coverage note. Noctumancer modifies the existing mystery variable without granting a second arcane progression; Fochlucan Lyrist explicitly selects both Sublime Chord and Druid tracks.

The twelve new feats are Melodic Casting, Captivating Melody, Lyric Spell, Extra Music, Snowflake Wardance, Dragonfire Inspiration, Song of the Heart, Words of Creation, Shadow Weave Magic, Favored Mystery, Shadow Cast and Brutal Throw. **Only Extra Music replaces a base definition**; it and Favored Mystery are repeatable. The other eleven feats and all ten new classes use `replaces_base: false`. Attribute and skill prerequisites are audited, including the INT/CHA gates for Words of Creation and the WIS gate for Shadow Weave Magic.

Erudite uses the complete Psion power-point table with an Intelligence bonus, an actual psionic manifester track and five bonus-feat slots. Recorded repertoire entries are checked against eligible Psion powers, power grade and Intelligence; spell-to-power conversion and daily unique selections remain explicit acquisition boundaries. Empty learning records do not grant the whole power catalog. Shadowcaster's mystery level, grade and fundamentals follow the requested formulas; mystery choices, paths and activation costs remain boundary-scoped.

The Wave 6 chassis and milestone formulas follow the supplied specification, including Shadowcaster's medium BAB, six skill points for Master of Masks and Lyric Thaumaturge, and the specified Legacy/Trickster advancement schedules. Bundled LST files supply class-skill lists and source context; differences between printings or imported tables do not silently override the requested formulas.

The Fochlucan case preserves all requested class totals: standard multiclass BAB is **+15** (1 Rogue + 1 Bard + 4 Druid + 0 Sublime Chord + 9 Lyrist), and Bard 2 does not prove third-level arcane casting for Sublime Chord entry. These are reported explicitly rather than granting an unsourced BAB point or certifying early entry. The Noctumancer title is historical: mystery level 13 does not prove ninth-level mysteries. The Hellfire case places Trickster 1–2 before Hellfire entry to respect the 12-rank cap; native Hellfire stays at level 3 and +6d6, while the optional beyond-cap interpretation is displayed separately as seven extra stages, +14d6 and total +20d6. Large-size entry, throwing-object damage, song/wardance conditions and converted powers require the recorded `Boundary:` adjudications. Zero acquisition errors retains its existing meaning and does not erase missing evidence.


Wave 7 has **105 unique MinMax feats and 42 twenty-level forum builds**, plus the three diagnostic cases. Inquisitor, Expanded Knowledge and Mindsight are upgraded in place. The nine genuinely new requested feats are supplemented by Darkstalker, Planar Touchstone and Song of the White Raven to meet the unique-feat target. All requested and supporting Wave 7 names were checked against all 30 SRD basics LST files before registration; none collided, and every Wave 7 definition uses `replaces_base: false`. All rule source keys are registered; `ss_minmax` now identifies Shining South, while the existing Savage Species feat uses `savage_species_minmax` with its matching source-qualified identity. Legacy Dweomerkeeper, Shadowlord and Thrallherd variable names remain available to the older cases.

The Wave 7 specification supersedes the historical Thrallherd schedule: manifesting advances at **2–9**, not 1, 2, 4–9. Its third-level psionic prerequisite uses the new `spellcasting_level` predicate and actual manifesting progression; Practiced Manifester cannot qualify by increasing ML alone. At progression 18 the Psion table supplies **280 base power points**, not 299; the recorded INT 20 character has 330 total points at ML 20. Leadership uses total character level plus CHA modifier plus Thrallherd level. Expanded Knowledge counts each recorded repeatable acquisition.

Virtuoso loses its first casting advance and then advances arcane casting at 2–10. Shared bardic-music uses and performance progression now stack Bard, Sublime Chord, Seeker of the Song, Lyric Thaumaturge, Fochlucan Lyrist and Virtuoso; Extra Music remains a separate +4 uses per acquisition. Suel Arcanamach has all ten CHA-based spontaneous slot and known-spell rows. Sand Shaper advances at 2–8 and 10; Walker advances at 1–4 and 6–9. Source-specific spell choices, conditions and encounter effects remain concise `Boundary:` notes.

The requested Shadow Pouncer has BAB **+15** (1 + 2 + 5 + 3 + 4), rather than +16, and cannot legally enter Master Thrower after only four base levels: BAB is +3 and Sleight of Hand's cross-class cap is 3.5 ranks. The **shared strict acquisition audit still rejects both requirements**. Its case report preserves those exact rejected decisions in the claims and labels only those named entry gates **Needs Ruling**, with an explicit pending annotation; it does not mark them satisfied or claim a DM has approved them. All other failed decisions remain errors. Thus zero errors in a conditional case report is not a certificate of legal entry. The supermount's actual BAB is **+20**, not +19. Mystic Theurge early entry, Sublime Chord Perform/training, Alternative Source Spell conversion, companion identity, teleport attacks, environmental effects and dry-lich costs retain their explicit evidence/ruling boundaries.

The user confirmed retaining unique registrations while supplementing the duplicate names, and retaining the requested twenty-level sequences with explicit pending DM entry rulings. The Suel case now also displays a **Needs Ruling** decision for Sublime Chord entry at level 16: its pre-entry Perform cross-class cap is 9 ranks, while the required 13 ranks lack a recorded class-skill source. This is added evidence disclosure, not an approved ruling or an alteration to the strict validator.

### Wave 8 qualification and mechanical boundaries

The six new cases retain their exact twenty-level class proportions. Acquisition histories record skill rank increments before prestige entry and actual spell learning at castable levels. The imported Mystic Theurge and Archmage profile entities previously had no entry conditions; optional native profile requirements now attach their actual modeled gates. Archmage counts distinct schools, and parameterized Skill Focus/Spell Focus selections keep their base feat category while remaining distinct choices. Entry tests reconstruct these histories and require every modeled requirement to return `Some(true)` for all thirteen prestige entries, including Mystic Theurge at 7, Arcane Hierophant at 11, and Archmage at 16. The cryomancer records fifth-level spells from at least five schools plus Finger of Death at seventh level; no entry ruling is substituted for those spells.

Wizard 5 bonus metamagic selections use the new `pool_feat` acquisition, which preserves the selected restricted pool during history replay and checks its capacity, feat prerequisites and eligibility. Piercing Cold and Persistent Spell use Wizard Feat; the Ranger 6 two-weapon build records its Ranger 2 combat style, which supplies Two-Weapon Fighting and Improved Two-Weapon Fighting. These are not charged against ordinary character-level feat slots. Parameterized selections such as Spell Focus (Evocation) now correctly spend one slot in their chosen pool. Other slot allocation, full skill point expenditure and spellbook acquisition costs remain within the existing acquisition-audit coverage limits.

These are the explicitly requested Wave 8 campaign profiles, not a certification that every supplied number or prerequisite matches the printed class. Their chassis, listed prerequisites, advancement and formula thresholds follow the objective exactly. In particular, Frost Mage uses the requested d6/good Fortitude and requested feature timing, Wild Mage uses the requested good Will/four skill points, Revenant Blade uses the requested d10/good Fortitude and Reflex, Constructor uses the requested d6/three-quarter BAB/two skill points and 2–10 advancement, and War Mind uses an existing Psychic Warrior manifesting track rather than its printed independent power table. Unmodeled printed eligibility (such as regional identity, special training, and some feats) is not silently certified by passing the modeled predicates.

Boundary: Druid 3 provides no wild shape, so the requested Arcane Hierophant case records Natural Spell without claiming that its complete feat qualification or use is legal unless a separate wild-shape source is acquired; this does not waive any modeled prestige-entry requirement.

Boundary: Companion identity, construct menu selections, ancestral and exotic-weapon stunt choices, cold-environment conditions, random wild-magic rolls, fate rerolls, planar breaches, activated chains and sweeping target geometry require explicit choices and encounter resolution; class variables expose the requested numerical limits and flags rather than executing those open-world effects.

The Fatespinner loses level-five casting and Constructor loses level-one manifesting. Practiced Spellcaster/Manifester increases CL/ML up to total Hit Dice but never effective progression, slots, power grade or base power points. Tests separately remove Practiced Manifester to verify Psion 19 and Psychic Warrior 17, verify maximum power grades 9 and 6, and check 311 base Psion PP plus the INT 20 bonus at ML 20.

Wave 8 verification covers every class level for all 72 module classes, all 117 registered feats, all 48 canonical case summaries, signature-feature thresholds, advancement schedules, source uniqueness against native modules and SRD basics, historical entries, and native Web case/class rendering. `PowerAttackMax` now resolves the stable BAB used by prerequisites so the War Mind entry check can evaluate a real recorded Power Attack acquisition without an unknown-variable diagnostic.

### Wave 9 qualification, sources and boundaries

All ten class profiles retain the objective's exact chassis, listed prerequisites, numeric formulas and advancement schedules. These requested campaign profiles are not a certification that every supplied rule matches the printed source. In particular, Fist of Zuoken advances an existing Psychic Warrior track at all ten levels; Pious Templar supplies the requested signature-feature profile without its independent spell table. Runescarred Berserker uses the requested skill points, rune-level progression and DRCold flag; Bone Knight uses the requested saves, bonecraft shield and death-strike timing. Open-world feature execution remains explicitly bounded in every progression row.

History-backed entry tests materialize pre-entry ranks, feats and spells with `build_at`. The objective says twelve prestige entries, but the exact six class sequences contain **eleven initial prestige entries** (2 + 1 + 2 + 2 + 2 + 2). Tests cover all eleven and additionally check the first base Psychic Warrior transition, for twelve entry queries, without relabeling that base class as prestige. The final Psychic Warrior return retains the same existing class track. No case-specific entry ruling replaces a failed requirement.

The bone-knight sample uses the SRD `None` deity (a divine philosophy) with Good/Law domains; native wildcard domain and favored-weapon entries are now interpreted as unrestricted choices, not literal names requiring an equipped item called ANY. Printed Karrnathi religious ordination remains a boundary condition.

Monk 1's Stunning Fist comes from the native Monk bonus selection and Improved Unarmed Strike from its class grant; neither spends an ordinary feat slot. Wizard 5's Energy Substitution uses the restricted Wizard Feat pool. Fighter 1 and Fighter 2 award Weapon Focus and Improved Feint through the actual Fighter Feat pool. The Invisible Blade has all five required early feats by character level five. Skill ranks are recorded at their acquisition levels, including cross-class Psicraft, Decipher Script and Search. Abjurant Champion now checks an actual recorded first-level-or-higher abjuration; Shield supplies it in the new Monk/Wizard case.

The existing imported Geometer LST has an unrelated class-skill list; its native profile instead follows the printed Complete Arcane list (Concentration, Craft, Decipher Script, Disable Device, all Knowledge skills, Profession, Search and Spellcraft). Bone Knight skills follow Five Nations. Nature's Warrior preserves its punctuated runtime/display name while an explicit `identity_key` supplies the objective's exact `35e:cw_w9:class:natures_warrior` identity; a sourced level alias connects the requested `ClassLevel_natures_20warrior` formulas to the lossless `ClassLevel_nature_27s_20warrior` variable, without a second registration.

Boundary: Druid four does not itself grant wild shape, and the requested Nature's Warrior advancement flag does not create that missing feature; actual shape access and Multiattack's three-natural-attack qualification require explicit character-feature evidence before those features can be used.

Boundary: Monk and Tashalatora stacking, held-ray delivery, rune crafting and costs, nature armament selections, bonecraft equipment, undead control and immunities, mettle and smite execution, elemental choices and Three Thunders aftermath, Residual Magic timing, glyph inscriptions, free feints and fear targets require explicit choices and encounter context.

Runescarred feat allocation: the specified eight feats also need Improved Bull Rush to qualify for Shock Trooper, exceeding the eight ordinary Human twenty-level feat slots. The user authorized one explicitly recorded UA flaw: Inattentive is selected at creation in the existing Flaw pool, grants one ordinary feat slot and applies its −4 Listen and Spot penalties. Improved Bull Rush is recorded before Shock Trooper; all nine requested/supporting ordinary feats fit the resulting nine slots. No prerequisite waiver is granted.

Tests cover all 82 module class level tables, 129 feat registrations, 54 case summaries, every requested class-feature threshold and advancement schedule, unique source registration and SRD-basics collision checks, historical entries, and native Web class and case rendering. Full skill-point expenditure, spellbook costs and open-world feature execution retain the existing bounded coverage limits.

### Wave 10 qualification, sources and boundaries

The ten new prestige profiles preserve the objective's exact chassis, prerequisites, formulas and advancement schedules. Every level row includes sourced coverage and a `Boundary:` note. These are the requested campaign profiles; passing their modeled gates does not certify omitted printed regional, racial, deity or special-training restrictions. The requested `cs_w10` source key is registered but has no standalone rule assigned in this batch; Blazing Berserker additionally registers its Sandstorm source.

All six new cases have recorded skill increments, feat acquisitions and required spell learning. Tests reconstruct all twelve initial prestige entries with `build_at` and require every modeled entry predicate to be positively satisfied. Shadow Adept automatically grants Insidious Magic, Pernicious Magic and Tenacious Magic at class level one; its level-five and level-ten metamagic awards have a restricted feat pool. Ranger two's recorded archery style grants Rapid Shot. Those class awards do not consume ordinary feat slots.

Exemplar's thirteen-rank prerequisite accepts any actual registered skill through `TYPE.ALL`. Both qualification and history replay enforce the selected skill's actual class/cross-class rank cap; an invented skill or an excessive rank total does not establish entry. Stormlord checks base Fortitude, so Great Fortitude does not substitute for its base-save prerequisite.

The five permanent incarnum feat grants contribute once each to the shared essentia pool. Tests verify pools of one, three and six in the relevant new cases and reject insufficient Constitution. Totem Rager's requested temporary rage essentia and Psycarnum Infusion's activation flag do not create duplicate permanent points.

Boundary: Totem Rager's requested feature counters do not advance the separate Totemist meldshaping table; actual binds, rage activation, opposing subtypes, unarmed hits and rend require subsystem choices and encounter context.

Boundary: Off-list spell research, metamagic allocations, psionic focus and powers, Shadow Weave shields and doubles, religious ordination, javelin and hammer equipment, storm effects, terrain and range, pin grapples, precision attack actions, skill mastery selections and lent-talent targets require explicit character choices and encounter resolution.

Verification covers all 92 module class tables, 141 feat registrations, 60 case summaries and case audits, recorded history frames at levels one through twenty, all new feature thresholds and casting schedules, unique sources against native rules and SRD basics, and native Web rendering. Historical entry proof is complete for the twelve new prestige entries; older approved Needs Ruling cases and missing legacy acquisition evidence retain their explicit limits. Replaying a legacy feat-only history does not invent missing skill, spell or choice evidence or certify every earlier entry. Full skill-point expenditure and spellbook costs retain existing bounded coverage limits.

### Wave 11 qualification, shared essentia and boundaries

All ten new prestige profiles preserve the exact requested chassis, class skills, listed requirements, advancement and thirty-nine feature formulas. Every level is sourced and has explicit bounded coverage. These are the requested campaign profiles, rather than a certification that every supplied number or abbreviated prerequisite matches the printed source. Unlisted racial, religious, regional, prior-death, ritual and special-training eligibility remains an explicit boundary.

All six cases retain their requested twenty-level class proportions, feat inventory and numerical outcomes. Recorded skill increments and real spell acquisitions establish all twelve new initial prestige entries; tests reconstruct pre-entry history with `build_at` and require every modeled check to return `Some(true)`. The Sapphire Hierarch / Ironsoul case uses LN to satisfy Incarnate's actual alignment restriction, with the SRD `None` deity philosophy and Law/Knowledge domains. Cleric and Paladin retain separate casting tracks; Hospitaler advances only the recorded Cleric track.

The user authorized exchanging the two Sacred Fist feat acquisition channels: Stunning Fist is the Monk-one bonus feat, Improved Grapple occupies an ordinary level-one feat slot, and Combat Reflexes remains the Monk-two bonus feat. Ordinary Stunning Fist requires BAB +8, so the originally requested channel could not satisfy Sacred Fist entry at character level seven with BAB +4. The exchange preserves all feats and levels without a prerequisite waiver or Needs Ruling. Improved Unarmed Strike remains a native Monk grant. Fiery Fist and Ki Blast are acquired only after their BAB thresholds. All six cases fit ordinary Human feat slots without another flaw.

Cobalt Expertise, Sapphire Smite, Cobalt Charge and Incarnum Spellshaping each add one permanent point to the existing shared essentia pool. Pool tests cover each relevant case, the combined nine Wave 10/11 permanent grants, and Constitution failures. These points do not grant each feature its own copy of the pool. Knight Phantom and Hospitaler bonus feats have restricted Fighter feat pools at the requested counter thresholds; choosing them remains explicit.

Boundary: Ironsoul equipment bonds, Sapphire smites and resistance, Soulcaster investment and distillation, chakra selections and capacity choices require explicit subsystem and encounter evidence; the requested feature counters do not infer an unspecified meldshaping advancement table or grant new soulmelds.

Boundary: Sacred Fist and Tattooed Monk progression, Ascetic stacking and tattoos require actual contributing class levels and selected features; the flags do not create absent Paladin, Ranger or Ninja levels, spend Stunning Fist uses or execute fire fists and force orbs.

Boundary: Phantom mounts, gaze targets, mounted full attacks and charge multipliers require actual mount movement, weapon identity and encounter geometry; Hospitaler healing and weekly disease removal require recorded resources and targets.

Boundary: Blood-component caster-level bonuses remain conditional, so they do not alter the verified unconditional CL totals; scarification, bloodwalk, fiendish graft rituals, Acolyte ability changes and outsider symbiosis require explicit campaign choices and encounter resolution.

Verification covers all 102 module class level tables, 153 feat registrations, 66 case summaries and case audits, recorded history frames through levels one to twenty, all new feature thresholds and casting schedules, unique registered rules and SRD-basics collision checks, feat prerequisite acceptance/rejection, and native Web rendering. The twelve Wave 11 prestige entries have complete modeled historical proof. Older approved Needs Ruling cases and missing legacy skill, spell or choice evidence retain their documented limits; replay does not invent missing evidence. Full skill-point expenditure, spellbook costs and open-world action execution retain existing bounded coverage.

### Wave 12 qualification, additive utterances and boundaries

All ten new prestige profiles preserve the objective's exact chassis, class skills, listed entry requirements, advancement schedules and forty-five class feature formulas. Every level is sourced and has a `Boundary:` note. These are the requested campaign profiles, rather than certification that every supplied number or abbreviated prerequisite matches its printed source. Special training, religious membership, starmetal consumption, ship ownership, alignment and other unlisted printed conditions remain explicit boundaries.

All six cases preserve their requested twenty-level class proportions and feat inventory. Recorded ranks and spell acquisitions establish all twelve initial prestige entries. Entry tests reconstruct the pre-entry state with `build_at` and require every modeled check to return `Some(true)`. Silver Pyromancer's cross-class Religion four and the Druid's Geography four are acquired incrementally within their actual caps. Quick Draw is selected at character level three, after Rogue has BAB +1, with Dodge at level one. Underfoot Combat and Confound the Big Folk follow recorded Tumble ten. Natural Spell is selected after Druid five actually grants wild shape. All six cases use ordinary Human feat slots without another flaw.

Weapon Finesse is acquired from the actual Fighter-one restricted pool; Ranger one's Track is an automatic native grant. Neither spends an ordinary feat slot. The imported Weapon Finesse formula used an undefined `SHIELDACCHECK` variable and duplicated the existing native attack-choice implementation. That exact source/target formula is now skipped; the existing native API still requires the actual chosen weapon and sourced shield penalty. A regression verifies that a Fighter bonus acquisition remains evaluable and can queue a rapier attack with a real shield penalty.

Brimstone Speaker and Fiendbinder each use an additive `modify_variable` contribution of `floor(class level × 4 / 5)` to `TruenamerEvolvingMindKnown`, with complete null stacking/condition fields and provenance. They neither redefine nor replace the base Truenamer count. Tests cover every level of each contribution, both twenty-level orders (5 + 8 + 4 = 17), and independent rounding (5 + floor(4/5) + floor(4/5) = 5). Base Crafted Tool, Perfected Map and Knowledge Focus values remain those of Truenamer five; no caster or additional base-class progression is inferred.

Green Star Adept, Silver Pyromancer, Stormcaster and Storm Magic expose conditional caster-level counters separately. They do not inflate unconditional effective casting, spell grades or the specified CL totals. Purify Spell and Consecrate Spell are registered as Metamagic; their descriptor counters do not cast spells or resolve sacred damage conversion.

Boundary: Starmetal transformation, construct traits, ability and natural-armor changes, adamantine DR, Silver Flame membership, turning, smites and holy-fire damage require explicit choices and encounter evidence.

Boundary: Weather-dependent magic, qualifying storm spells, thunderclap saves, storm immunity, chosen waters, shoal movement, aquatic forms and companion soulmeld sharing require actual environmental, form and target context.

Boundary: Ship ownership and crews, leadership cohorts, reputation and fear, acrobatic charges, relative-size tactics, tracking marks, nonlethal applicability and studied death attacks require explicit campaign assets and encounter resolution.

Boundary: Skill Knowledge's two-class-skill counter requires actual selected skills and the campaign's variant rules; it does not silently make every skill a class skill or waive historical rank caps.

Boundary: Actual utterances and checks, metautterance use, fire and flight activation, fiend identity and CR, contracts, gifts, summons and tormented-soul expenditure require explicit character choices and encounter resolution.

Verification covers all 112 module class tables, 165 feat registrations, 72 case summaries and case audits, recorded history frames at levels one through twenty, all new feature thresholds and advancement schedules, unique rules and SRD-basics collision checks, feat acceptance/rejection and native Web case/class rendering. All twelve new prestige entries have complete modeled historical proof. Older approved Needs Ruling cases and missing legacy skill, spell or choice evidence retain their documented limits; replay does not invent missing evidence. Full skill-point expenditure, spellbook costs and open-world action execution retain existing bounded coverage.

### Wave 13 milestone, qualification and boundaries

The inventory now contains 200 unique full-level classes: 50 base and 150 prestige, including all 122 MinMax module classes. The ten new prestige profiles preserve the objective's exact chassis, class skills, listed entry conditions, advancement schedules and thirty-eight feature formulas. Every level row has a source and `Boundary:` coverage. These requested campaign profiles do not certify omitted printed religious, regional, racial, training or feature-access conditions.

The six cases preserve all requested twenty-level class proportions, feat inventory, BAB and subsystem totals. Recorded rank increments, spell learning and feat chronology establish **fourteen initial prestige entries** (2 + 2 + 2 + 2 + 3 + 3). Tests reconstruct each pre-entry state with `build_at` and require every modeled predicate to return `Some(true)`, with no new entry waiver or Needs Ruling. The Cleric profiles use the SRD `None` deity philosophy and Knowledge/Law domains; the Knowledge domain supplies class access to Planes ranks. This does not certify simultaneous membership in Heironeous and Silver Flame orders.

Ranger one grants Track and Ranger three grants Endurance automatically; neither spends an ordinary feat slot. All six examples use ordinary Human feat slots without another flaw. The Quori case retains its requested Kalashtar-themed title while using the explicit Human feat-allocation profile; it grants no Kalashtar racial mechanics. Actual racial eligibility and a racial conversion require separate evidence.

Boundary: Druid three does not provide wild shape, and Windwalker advances only casting; the specified Natural Spell is recorded under the existing bounded feat profile but needs a separate real wild-shape source before its complete qualification and use can be claimed.

The three psionic advancement tables have exact gaps: Flayerspawn advances at 2, 4, 5, 7, 8 and 10; Ectopic Adept advances at 2–5; Quori Mindhunter advances at 1–4. The first new Psion case reaches effective level 15, ML 19, and 242 PP (195 base plus 47 INT bonus); the second reaches effective level 16, ML 20, and 271 PP (221 base plus 50 INT bonus). Removing Practiced Manifester returns ML to 15/16 without changing advancement. Public entry-predicate probes accept grade-eight powers and reject grade nine in both final cases, even with the ML bonus. Overchannel is not applied without its explicit activation and costs.

Boundary: Shining Blade activations, selected weapons, exorcism, good-weapon tiers, fiendish-lure resistance, warding flame, Shaundakul windsong, flight and air mastery require actual religious, equipment, target and environmental evidence.

Boundary: Alchemy speed, ingredients and XP costs, selected spellvials and universal brews, poison resistance, investigative clues, contacts, lies and true-seeing expenditure require actual crafting or investigation evidence and encounter resolution.

Boundary: Illithid lineage, bonus feat selections, blast uses, tentacle attacks, construct forms, HP, simultaneous creation costs and rapid-creation actions require explicit character choices, powers and encounter context.

Boundary: Quori and dream targets, nightmare touch, rebuking and dream exorcism, detect-thoughts access, selected scanned targets, combat telepathy, racial stalker training, ancient foes, uncanny dodge, darkvision and death blows require explicit character and encounter evidence.

Boundary: Action Boost and Heroic Spirit expose the requested die-step and extra-point counters; they do not create an action-point subsystem, roll action dice or replenish resources without the campaign's explicit action-point rules.

Verification covers all 122 module class tables, 177 registered feats, 78 case summaries and case audits, recorded history frames through levels one to twenty, all new feature thresholds and advancement schedules, unique definitions and SRD-basics collision checks, feat acquisition acceptance/rejection, psionic grade boundaries and native Web class/case rendering. The fourteen new prestige entries have complete modeled historical proof. Older approved Needs Ruling cases and missing legacy skill, spell or choice evidence retain their documented limits; replay does not invent missing evidence. Full skill-point expenditure, spellbook costs and open-world action execution retain existing bounded coverage.
