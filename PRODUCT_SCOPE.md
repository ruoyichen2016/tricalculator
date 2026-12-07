# PCGen-Rust 产品范围

## 目标

- 多版本 d20 桌面角色规则引擎：原生支持 **D&D 3.0e**、**D&D 3.5e**、**Pathfinder 1e Core（35 技能）**、**Pathfinder 1e Unchained（12 合并技能）** 与**逐级混版（3.P）**，通过无坐标抽象值内核（$\mathcal{U}$）与 8 轴正交 `RuleLens`（$\Pi$）直接投影，不做版本间 AST 互转。
- 严格隔离的可选外部扩展包（`extensions/<pack_id>/`，如 `extensions/pf1_crpg/` 提供 `ext:pf1_crpg:11skill`，`extensions/pf1_eitr/` 提供 Elephant in the Room 专长税减免透镜 `ext:pf1_eitr:feat_tax` 与整合战斗选项），核心代码与 `data/` 保持纯桌面官方规则、零 `ext:` 引用。
- 玩家角色 1–20 级。
- 属性、统一 `CreatureBody` 与有序 `Inherited → Acquired` `TemplateTransform`（含 `Augmented <PriorType>` 亚种保留、`Living Construct` Warforged 保护、`Nonability`〔`—`〕在 3.5e 0-CON-HP 与 PF1e CHA-to-HP/Fort 以及 LA vs CR 透镜下的投影、`SizeTransform` / `HitDieTransform` / `MovementTransform`、`MonsterAdvancement` 怪物 HD/体型推进算子与无自举时序 `audit_build`）、结构化种族谱系与参数化怪物进阶底盘（全部 47 份 `data/books/**/races*.toml` 中的 1,026 个种族按 `species_family` 与 `branch_axis` 分层；**224** 项 `MonsterAgeTier` 全部由编译期从 **28** 组紧凑参数化声明〔11 组 `[[true_dragons]]`、16 组 `[[tiered_species]]`、1 组 `[[parametric_species]]`〕确定性展开，平铺 `monster_age_tier` 归零，8 份压缩 TOML 净减 5,154 LOC / 331,992 B，并隔离 **7** 项 `AdvancedVariant` 独立进阶怪物与 **46** 项 `PrebakedTemplate`；支持 `PRERACE` 的 `counts_as` / `species_family` / `serves_as` 匹配与 `SlotPartition::Traits`〔`traits.*`〕PF1 替代种族特性 ART `SlotTree ⊗` 冲突检测——覆盖全部 7 个 `pf1_crb` 核心种族共 27 项 ART 以及 18 个 `pf1_advanced` 特色种族与异界血裔共 48 项 ART，总计 25 个 PF1 种族 / 75 项 ART）、`StatDAG` 全链路加值溯源拆解（`CharacterSnapshot` 活跃/抑制加值来源追踪、零 JS Web `<details>` 溯源面板与 LuaLaTeX 第 1 页 AC/豁免溯源标注）、职业、专长、技能、豁免、BAB、AC、HP、多模态武器与握持拓扑、装备、法术（含奥术师混合施法与非 Vancian 五大子系统）、灵能、三层随从与默认直连 `EncounterLedger` 的遭遇状态机。
- Gestalt、双进阶职业、可交换变体组合（`SlotTree`：`chassis.*` / `features.*` / `traits.*`）、archetype/substitution、faith/divine lanes。
- 仓内自包含的模块化 RAW TOML 规则库（`data/books/` + `data/lenses/` + `data/profiles/*.toml`，共 127 目录 / 115 书目 / 6 Profile，含纯桌面 `pf1_crb` 与 `pf1_advanced`：`pf1_core`/`pf1_unchained` 聚合 `classes=38, feats=169, spells=77, races=25 [7 Core + 10 Featured + 8 Heritages, 75 ARTs], items=64, variants=12`，严格隔离 WotC 书目，以及 **15 个 PF1/混版黄金构筑**验证），兼容 PCGen `.pcc/.lst/.pcg` 导入导出与 **FoundryVTT D35E/PF1 双向导入/导出**（`pcgen-import::import_foundry_actor_json`、`pcgen import-foundry`、Web `POST /api/characters/import-foundry` 与 `/build` 零 JS 导入表单）；全部旧原生存档（`SAVE_SCHEMA` 1/2/3 与 65 项退役 `ClassPlay` 遭遇镜像）无损迁移外置至独立 crate `pcgen-save-migrate`（含独立二进制与 `pcgen migrate-save`），核心与构建 crate 保持 100% 纯当前 `SAVE_SCHEMA = 3`。
- 交互式构筑、跨透镜对比与遭遇体验：`pcgen-builder`（`creation/ancestry.rs`〔含 `MonsterProgressionGroup`/`group_progression_tiers` 与 `AdvancedVariant` 隔离〕、`fcb.rs`、`archetypes.rs`）、`pcgen-engine-core::lens_diff`、`pcgen-cli`（`compare-lenses`、`import-foundry`、`play {status,rest,wield,flex,aura}`、`batch-export`、`migrate-save`、`list-races [--include-monsters]`、`--racial-trait`、`--acquired-template <ID>@<LEVEL>`、`--fcb`、`--archetype` / `level-up --preview`）与 `pcgen-web`（`/lens-diff` 零 JS 跨透镜并排对比、`/build` + `/editor` 上的零 JS 两级「Species Family → Branch」选择器、参数化底盘/档位标签与 `Advanced` 徽章、PF1 ART `SlotTree ⊗` 冲突预览徽章、有序 Inherited/Acquired 模板与实时 `CreatureBody` 卡片、FoundryVTT Actor JSON 零 JS 导入、含 `progression_ref` 的 `/api/options/races`、交互式分数 FCB 与变体冲突预览）协同一致；Web 零 JS 遭遇/决策台（`/class-play`、`PlayResult::apply_to` 原子提交 `EncounterLedger` 并即时反映至 `/play-cards` 与 `/characters/{id}/export/tex`，以及 `/play-cards` 与 `/decisions` 上的 `WieldTopology` 握持模式切换、Martial Flexibility 专长链选择、Shaman 每日灵魂重绑与 Skald `AuraConsent` 同意矩阵）。
- CLI + 零 JS Web 工作台（全站统一 `DecisionStatus` 状态徽章与 `StatDAG` `<details>` 加值溯源）+ 透镜与 `CreatureBody` 感知 `pcgen-output`（7 种格式，含 Foundry VTT D35E 与 PF1 JSON，完整呈现 `progression_ref` 与 `AdvancedVariant`）+ 外部只读 LuaLaTeX 矢量人物卡（`pcgen-tex::build_sheet_extras`，Neo-Arcane / Ink-Saver，含真实溢出续页附录 `pages/appendix.rs`、CJK/OpenType 字体回退、PF1 专用条带与第 1 页 `StatDAG` 溯源标注）+ 全离线四二进制发布包（`scripts/package_release.py` 打包 `pcgen-web` / `pcgen` / `pcgen-save-migrate` / `pcgen-validate`、透镜与 PF1 书目、预编译 `GLADPK03` `.gladpack`、`run-offline.sh` 与 `BETA_READINESS_CHECKLIST.md`）。

## 明确包含

- 灵能：职业、威力、显能者等级、灵能点、威力 DC。
- Gestalt：并行 lane、best HP/BAB/豁免、技能并集、双进阶、slot cost。
- 信仰：deity/domains、多神术 lane、FaithPolicy。
- 迁移期保留 lowered / legacy / unsupported 统计。
- 数据集覆盖：3.0 SRD 与 3.5e RSRD 均在范围内；DS-3E 作回归代理，
  DS-35E 作主验收（见 `docs/TESTING.md` 第 7 节）。
- 职业变体：PF archetype 与 3.5e ACF 是**同一机制**的两种方言
  （`CATEGORY:Archetype` / `CATEGORY:ACF`），引擎都识别，按 ACF 类型标签
  寻址替换（见 `docs/PF35E_EXTENSION.md` 第 5 节）。
  **Unearthed Arcana 等 3.5e 原生 ACF 资料因此可直接使用**
  （实测 UA 产出 28 个变体），但这些资料**尚未纳入验收 cohort**：
  可用 ≠ 已验收。
- KIT / COMPANIONMOD 声明式定义导入与统计（in scope，计入 DS-35E 分母）；
  KIT 运行时随机展开（P4-KIT-2）deferred，见 `docs/archive/P4_DECISIONS.md`。
- 怪物记录（含 monster HD、natural attacks 等）计入范围与覆盖分母。

## 非目标

- 完整 PCGen Java 插件生态。
- 全部历史 tag、第三方资料、所有旧 `.pcg`。
- 旧 Swing/JavaFX GUI。
- 在运行时解析 `.lst`。
- 把派生值写回存档。
- 为了“兼容”而恢复多套并行规则模型。
- XP 表升级计算（G3，P4-DEC-2 结论：dropped；注：3.5e 购点建卡已在 `pcgen-builder::point_buy` 与 `pcgen-cli create --point-buy` 中按个人建卡器需求实装）。
