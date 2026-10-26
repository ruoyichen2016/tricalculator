# Class Implementation Audit & Development Standard

## 1. Definition of Done (DoD) for Classes

Every base class or prestige class added to the native rules database (`data/rules/*.json`) must satisfy the following **bounded 4-layer closure** without entering unbounded edge-case recursion:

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

## 2. Verified Base Classes Inventory (43 Base Classes)

| Sourcebook | Classes | Rule Module | Status |
|---|---|---|---|
| **Player's Handbook (PHB I)** | Barbarian, Bard, Cleric, Druid, Fighter, Monk, Paladin, Ranger, Rogue, Sorcerer, Wizard (11) | `data/rules/core-classes.rules.json` | Verified (`class_registry`) |
| **Expanded Psionics Handbook (XPH / SRD)** | Psion, Psychic Warrior, Soulknife, Wilder (4) | `data/rules/expanded-base-classes.rules.json` | Verified (`class_registry`) |
| **Player's Handbook II (PHB II)** | Beguiler, Dragon Shaman, Duskblade, Knight (4) | `data/rules/phb2-classes.rules.json`, `data/rules/fixed-list-casters.rules.json` | Verified (`class_registry`) |
| **Complete Adventurer (CAd)** | Ninja, Scout, Spellthief (3) | `data/rules/complete-adventurer.rules.json` | Verified (`class_registry`) |
| **Complete Arcane (CAr)** | Warmage, Warlock, Wu Jen (3) | `data/rules/complete-arcane.rules.json`, `data/rules/rainbow-warweaver.rules.json` | Verified (`class_registry`) |
| **Complete Divine (CD)** | Favored Soul, Shugenja, Spirit Shaman (3) | `data/rules/complete-divine-classes.rules.json`, `data/rules/joker-classes.rules.json`, `data/rules/expanded-base-classes.rules.json` | Verified (`class_registry`) |
| **Complete Psionic (CPsi)** | Ardent, Divine Mind, Lurk (3) | `data/rules/ardent.rules.json`, `data/rules/complete-psionic.rules.json`, `data/rules/lurk.rules.json` | Verified (`class_registry`) |
| **Complete Warrior (CW)** | Hexblade, Samurai, Swashbuckler (3) | `data/rules/complete-warrior-classes.rules.json`, `data/rules/martial-classes.rules.json` | Verified (`class_registry`) |
| **Heroes of Horror (HoH)** | Archivist, Dread Necromancer (2) | `data/rules/fixed-list-casters.rules.json`, `data/rules/expanded-base-classes.rules.json` | Verified (`class_registry`) |
| **Dungeonscape (DS)** | Factotum (1) | `data/rules/expanded-base-classes.rules.json` | Verified (`class_registry`) |
| **Dragon Magic (DM)** | Dragonfire Adept (1) | `data/rules/expanded-base-classes.rules.json` | Verified (`class_registry`) |
| **Tome of Battle (ToB)** | Crusader, Swordsage, Warblade (3) | `data/rules/martial-classes.rules.json`, `data/rules/incarnum-classes.rules.json` | Verified (`martial_case`, `incarnum_case`) |
| **Magic of Incarnum (MoI)** | Totemist (1) | `data/rules/incarnum-classes.rules.json` | Verified (`incarnum_case`) |
| **Unearthed Arcana (UA)** | Sneak Attack Fighter (1) | `data/rules/incarnum-classes.rules.json` | Verified (`incarnum_case`) |

---

## 3. Verified Prestige Classes Inventory (35 Prestige Classes)

| Sourcebook | Prestige Classes | Rule Module | Status |
|---|---|---|---|
| **Dungeon Master's Guide (DMG / SRD)** | Arcane Archer, Arcane Trickster, Archmage, Assassin, Blackguard, Dragon Disciple, Duelist, Dwarven Defender, Eldritch Knight, Hierophant, Horizon Walker, Loremaster, Mystic Theurge, Shadowdancer, Thaumaturgist (15) | `data/rules/dmg-and-complete-prestige.rules.json` | Verified (`class_registry`) |
| **Complete Arcane (CAr)** | Initiate of the Sevenfold Veil, Mage of the Arcane Order, Sublime Chord (3) | `data/rules/dmg-and-complete-prestige.rules.json` | Verified (`class_registry`) |
| **Complete Divine (CD)** | Church Inquisitor, Contemplative, Radiant Servant of Pelor, Rainbow Servant, Sacred Exorcist (5) | `data/rules/rainbow-warweaver.rules.json`, `data/rules/joker-classes.rules.json`, `data/rules/dmg-and-complete-prestige.rules.json` | Verified (`native_database`, `joker_case`, `class_registry`) |
| **Complete Mage (CM)** | Abjurant Champion, Unseen Seer (2) | `data/rules/dmg-and-complete-prestige.rules.json` | Verified (`class_registry`) |
| **Complete Warrior (CW)** | Frenzied Berserker, Kensai (2) | `data/rules/dmg-and-complete-prestige.rules.json` | Verified (`class_registry`) |
| **Player's Guide to Faerûn (PGtF)** | Incantatrix, Spellguard of Silverymoon (2) | `data/rules/rainbow-warweaver.rules.json`, `data/rules/joker-classes.rules.json` | Verified (`native_database`, `joker_case`) |
| **Heroes of Battle (HoB)** | War Weaver (1) | `data/rules/rainbow-warweaver.rules.json` | Verified (`native_database`) |
| **Book of Exalted Deeds (BoED)** | Exalted Arcanist (1) | `data/rules/joker-classes.rules.json` | Verified (`joker_case`) |
| **Tome of Battle (ToB)** | Ruby Knight Vindicator (1) | `data/rules/martial-classes.json` | Verified (`martial_case`) |
| **Shining South (ShS)** | Crinti Shadow Marauder (1) | `data/rules/martial-classes.rules.json` | Verified (`martial_case`) |
| **Magic of Incarnum (MoI)** | Incandescent Champion, Umbral Disciple (2) | `data/rules/incarnum-classes.rules.json` | Verified (`incarnum_case`) |
